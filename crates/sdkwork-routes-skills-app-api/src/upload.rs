//! One-shot skill package ZIP upload and download of the stored archive.
//!
//! The App API accepts the archive inside a JSON body as base64 because the
//! surface has no multipart pipeline. Decoding, inspection, and
//! content-addressed storage live in `sdkwork-routes-skills-common` so the
//! Backend API archive upload (`skillPackages.uploadArchive`) enforces the
//! identical bounds on the same store. This module keeps only the
//! self-service aggregate mapping: the uploaded skill becomes an active
//! package with a published artifact in this one call.
//!
//! `SKILL.md` may sit at the ZIP root or inside one top-level directory, which
//! is how desktop ZIP tools usually pack a folder. Only `name` and
//! `description` of its YAML frontmatter are read here; every other frontmatter
//! key is preserved as uploaded data and ignored.

use axum::{
    body::Body,
    extract::{Extension, Path as AxumPath, State},
    http::{header, HeaderValue, StatusCode},
    response::Response,
    Json,
};
use sdkwork_intelligence_skills_service::SkillsRepository;
use sdkwork_routes_skills_common::mapper::self_service_package_aggregate;
use sdkwork_routes_skills_common::{
    archive_file_stem, attach_trace_header, create_skill_package, ensure_app_package_visible,
    finish_api_json, list_artifacts, parse_resource_id, prepare_stored_archive, sha256_hex,
    ApiProblem, CreateSkillArtifactCommand, CreateSkillPackageCommand, SdkWorkListQuery,
    SkillArchiveError, SkillArchiveStore,
};
use sdkwork_skills_contract::{
    SkillArtifactRecord, SkillArtifactSource, SkillArtifactStatus, SkillInvocationKind,
    SkillPackageRecord, SkillVisibility,
};
use sdkwork_web_core::WebRequestContext;
use serde::{Deserialize, Serialize};

use crate::handlers::AppState;
use crate::SkillsAppRequestContext;

/// Version label of the artifact published for a freshly uploaded package.
const UPLOAD_VERSION_LABEL: &str = "1.0.0";
/// Entrypoint of an uploaded skill package.
const UPLOAD_ENTRYPOINT: &str = "SKILL.md";
/// Security profile every uploaded skill package is published under.
const UPLOAD_SECURITY_PROFILE: &str = "skills.standard";
/// `skill_key` segment length bound (the dotted prefix and `.zip` suffix aside).
const MAX_SKILL_SLUG_CHARS: usize = 100;
/// Fallback display name when neither the request nor the frontmatter names one.
const FALLBACK_DISPLAY_NAME: &str = "Uploaded Skill";

/// App-api upload command. Tenant, organization, and actor are never accepted
/// from the body: they come from the authenticated request context.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UploadSkillPackageCommand {
    /// Original archive file name; also the fallback name when the frontmatter
    /// names none.
    pub file_name: String,
    /// Base64 of the ZIP archive bytes.
    pub archive: String,
    /// Optional display name; defaults to the frontmatter `name`.
    #[serde(default)]
    pub display_name: Option<String>,
    /// Optional summary; defaults to the frontmatter `description`.
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Accepted for wire compatibility with the self-service surface. The
    /// self-service aggregate always publishes tenant visibility, so the value
    /// is deliberately not used to widen the package.
    #[serde(default)]
    pub visibility: Option<SkillVisibility>,
}

/// Response envelope payload: the created package and its published artifact.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadedSkillPackage {
    pub package: SkillPackageRecord,
    pub artifact: SkillArtifactRecord,
}

/// `POST /app/v3/api/skill_packages/upload`
pub(crate) async fn upload_package<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    Extension(context): Extension<SkillsAppRequestContext>,
    Json(body): Json<UploadSkillPackageCommand>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let store = state.archive_store.clone();
            // Decoding, ZIP inspection, and the local write are blocking local
            // work, kept off the request executor. Their bounds are the archive
            // limits in the common store, so the task cannot run away with
            // process memory.
            let command =
                tokio::task::spawn_blocking(move || prepare_upload(store.as_ref(), &body))
                    .await
                    .map_err(|error| {
                        ApiProblem::internal_server_error(format!(
                            "skill archive preparation task failed: {error}"
                        ))
                    })?
                    .map_err(ApiProblem::from)?;
            // The self-service aggregate forces an active package with a
            // published initial artifact, so the uploaded skill is installable
            // as soon as this call answers.
            let (package, initial_artifact) = self_service_package_aggregate(
                context.tenant_id,
                context.organization_id,
                context.actor_id,
                command,
            );
            let created =
                create_skill_package(state.service.as_ref(), package, initial_artifact).await?;
            // `create_skill_package` answers the package only; the freshly
            // created package has exactly its initial artifact, so the artifact
            // row is read back instead of being guessed from the command.
            let artifacts = list_artifacts(
                state.service.as_ref(),
                context.tenant_id,
                context.organization_id,
                created.item.id,
                &SdkWorkListQuery::default(),
            )
            .await?;
            let artifact = artifacts
                .items
                .into_iter()
                .find(|candidate| candidate.version_label == UPLOAD_VERSION_LABEL)
                .ok_or_else(|| {
                    ApiProblem::internal_server_error(
                        "the uploaded artifact row is not readable after creation",
                    )
                })?;
            Ok(UploadedSkillPackage {
                package: created.item,
                artifact,
            })
        }
        .await,
    )
}

/// `GET /app/v3/api/skill_packages/{packageId}/artifacts/{artifactId}/download`
pub(crate) async fn download_package_artifact<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    Extension(context): Extension<SkillsAppRequestContext>,
    AxumPath((package_id, artifact_id)): AxumPath<(String, String)>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    let archive = async {
        let package_id = parse_resource_id(&package_id, "packageId")?;
        let artifact_id = parse_resource_id(&artifact_id, "artifactId")?;
        // Reading the archive is a package-scoped view, so the parent package
        // must be catalog-visible first: an invisible package answers the same
        // 404 as its retrieve operation.
        ensure_app_package_visible(
            state.service.as_ref(),
            context.tenant_id,
            context.organization_id,
            context.actor_id,
            package_id,
            &context.viewer_role_codes,
        )
        .await?;
        let artifact = state
            .service
            .get_artifact(
                context.tenant_id,
                context.organization_id,
                package_id,
                artifact_id,
            )
            .await
            .map_err(ApiProblem::from)?;
        let (storage_key, expected_checksum, expected_size) = match artifact.source {
            SkillArtifactSource::Upload {
                storage_key,
                checksum_sha256,
                size_bytes,
            } => (storage_key, checksum_sha256, size_bytes),
            // This route serves archives this service stored. A Drive, Git, or
            // directory artifact has no local bytes, so it is not found here.
            _ => {
                return Err(ApiProblem::not_found(
                    "skill artifact is not an uploaded archive",
                ));
            }
        };
        let store = state.archive_store.clone();
        let bytes = tokio::task::spawn_blocking(move || store.read(&storage_key))
            .await
            .map_err(|error| {
                ApiProblem::internal_server_error(format!(
                    "skill archive read task failed: {error}"
                ))
            })?
            .map_err(ApiProblem::from)?;
        let size = u64::try_from(bytes.len())
            .map_err(|_| ApiProblem::internal_server_error("stored archive size overflowed"))?;
        if size != expected_size {
            return Err(ApiProblem::internal_server_error(
                "stored skill archive does not match its recorded size",
            ));
        }
        if sha256_hex(&bytes) != expected_checksum {
            return Err(ApiProblem::internal_server_error(
                "stored skill archive does not match its recorded checksum",
            ));
        }
        Ok(bytes)
    }
    .await;

    match archive {
        Ok(bytes) => archive_download_response(&ctx, bytes),
        Err(problem) => problem.into_response_for(&ctx),
    }
}

fn archive_download_response(ctx: &WebRequestContext, bytes: Vec<u8>) -> Response {
    let content_length = bytes.len();
    let mut response = Response::new(Body::from(bytes));
    *response.status_mut() = StatusCode::OK;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/zip"),
    );
    // `Body::from(Vec<u8>)` has an exact length; declare it so the caller can
    // size the download without buffering, as the SDK contract promises.
    if let Ok(value) = HeaderValue::from_str(&content_length.to_string()) {
        headers.insert(header::CONTENT_LENGTH, value);
    }
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment"),
    );
    attach_trace_header(&mut response, &ctx.resolved_trace_id());
    response
}

/// Stores the uploaded archive through the shared common store and maps it to
/// a package create command. Runs on a blocking worker thread.
fn prepare_upload(
    store: &SkillArchiveStore,
    body: &UploadSkillPackageCommand,
) -> Result<CreateSkillPackageCommand, SkillArchiveError> {
    // The self-service aggregate always publishes tenant visibility. The field
    // is accepted for wire compatibility and deliberately not honored, so a
    // caller cannot widen the package scope through the upload body.
    let _requested_visibility = body.visibility;
    let stored = prepare_stored_archive(store, &body.archive)?;
    let metadata = &stored.metadata;
    let checksum_sha256 = stored.checksum_sha256;
    let storage_key = stored.storage_key;
    let size_bytes = stored.size_bytes;

    let file_stem = archive_file_stem(&body.file_name);
    let frontmatter_name = metadata
        .name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let fallback_name = if file_stem.is_empty() {
        FALLBACK_DISPLAY_NAME
    } else {
        file_stem.as_str()
    };
    let resolved_name = frontmatter_name.unwrap_or(fallback_name);
    let display_name = body
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(resolved_name)
        .to_string();
    let slug = resolve_skill_slug(resolved_name, &checksum_sha256);
    let skill_key = format!("skill.{slug}");
    let summary = body
        .summary
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| {
            metadata
                .description
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
        });

    Ok(CreateSkillPackageCommand {
        skill_key,
        package_key: Some(format!("skill.{slug}")),
        code: slug,
        display_name,
        summary,
        description: None,
        categories: body
            .categories
            .iter()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .collect(),
        tags: body
            .tags
            .iter()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .collect(),
        // Role assignment is an administrator decision and stays empty on the
        // self-service path.
        allowed_role_codes: Vec::new(),
        cover_ref: None,
        screenshot_refs: Vec::new(),
        status: None,
        // The self-service aggregate publishes tenant visibility regardless.
        visibility: Some(SkillVisibility::Tenant),
        featured: false,
        sort_weight: 0,
        initial_artifact: CreateSkillArtifactCommand {
            version_label: UPLOAD_VERSION_LABEL.to_string(),
            source: SkillArtifactSource::Upload {
                storage_key,
                checksum_sha256,
                size_bytes,
            },
            invocation_kind: SkillInvocationKind::LocalWorkflow,
            entrypoint: UPLOAD_ENTRYPOINT.to_string(),
            input_schema: serde_json::json!({}),
            output_schema: serde_json::json!({}),
            config_schema: serde_json::json!({}),
            default_config: serde_json::json!({}),
            security_profile_id: Some(UPLOAD_SECURITY_PROFILE.to_string()),
            // `self_service_package_aggregate` forces publication; setting it
            // here keeps the command self-describing.
            status: Some(SkillArtifactStatus::Published),
            capability_keys: Vec::new(),
        },
    })
}

/// Lowercases the name and keeps `[a-z0-9_-]`, turning whitespace runs into one
/// `-` and dropping every other character.
fn resolve_skill_slug(name: &str, checksum_sha256: &str) -> String {
    let mut raw = String::new();
    for character in name.chars() {
        let character = character.to_ascii_lowercase();
        if character.is_ascii_alphanumeric() || character == '_' || character == '-' {
            raw.push(character);
        } else if character.is_whitespace() {
            raw.push('-');
        }
    }
    let mut collapsed = String::with_capacity(raw.len());
    for character in raw.chars() {
        if character == '-' && collapsed.ends_with('-') {
            continue;
        }
        collapsed.push(character);
    }
    let truncated: String = collapsed
        .trim_matches('-')
        .chars()
        .take(MAX_SKILL_SLUG_CHARS)
        .collect();
    let truncated = truncated.trim_end_matches('-').to_string();
    if truncated
        .chars()
        .any(|character| character.is_ascii_alphanumeric())
        || truncated.contains('_')
    {
        return truncated;
    }
    // A name written entirely in non-Latin script has no legal slug characters;
    // the content hash keeps the derived `skill_key` stable and valid.
    let digest = checksum_sha256.get(..12).unwrap_or(checksum_sha256);
    format!("upload-{digest}")
}

#[cfg(test)]
pub(crate) fn skill_slug_for_test(name: &str, checksum_sha256: &str) -> String {
    resolve_skill_slug(name, checksum_sha256)
}
