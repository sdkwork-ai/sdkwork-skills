//! One-shot skill package ZIP upload and download of the stored archive.
//!
//! The App API accepts the archive inside a JSON body as base64 because the
//! surface has no multipart pipeline. The archive is decoded, bounded, checked
//! for unsafe entry paths and decompression bombs, inspected for `SKILL.md`, and
//! stored in a content-addressed local directory before the package aggregate is
//! created through the existing self-service service operation.
//!
//! `SKILL.md` may sit at the ZIP root or inside one top-level directory, which
//! is how desktop ZIP tools usually pack a folder. Only `name` and
//! `description` of its YAML frontmatter are read here; every other frontmatter
//! key is preserved as uploaded data and ignored.

use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    body::Body,
    extract::{Extension, Path as AxumPath, State},
    http::{header, HeaderValue, StatusCode},
    response::Response,
    Json,
};
use base64::Engine as _;
use sdkwork_intelligence_skills_service::SkillsRepository;
use sdkwork_routes_skills_common::mapper::self_service_package_aggregate;
use sdkwork_routes_skills_common::{
    attach_trace_header, create_skill_package, ensure_app_package_visible, finish_api_json,
    list_artifacts, parse_resource_id, ApiProblem, CreateSkillArtifactCommand,
    CreateSkillPackageCommand, SdkWorkListQuery,
};
use sdkwork_skills_contract::{
    is_valid_archive_storage_key, SkillArtifactRecord, SkillArtifactSource, SkillArtifactStatus,
    SkillInvocationKind, SkillPackageRecord, SkillVisibility, MAX_UPLOADED_ARCHIVE_BYTES,
};
use sdkwork_web_core::WebRequestContext;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::ZipArchive;

use crate::handlers::AppState;
use crate::SkillsAppRequestContext;

/// Environment variable naming the local root the archives are stored under.
pub const ARCHIVE_STORAGE_ROOT_ENV: &str = "SDKWORK_SKILLS_ARCHIVE_ROOT";

/// Default archive root, relative to the service working directory.
pub const DEFAULT_ARCHIVE_STORAGE_ROOT: &str = "var/skill-uploads";

/// A ZIP this service will store, counted before decompression.
const MAX_ARCHIVE_ENTRIES: usize = 512;
/// Upper bound of the sum of all declared uncompressed entry sizes.
const MAX_EXTRACTED_BYTES: u64 = 64 * 1024 * 1024;
/// Upper bound of one `SKILL.md` frontmatter document.
const MAX_SKILL_MD_BYTES: u64 = 256 * 1024;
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

/// Local, content-addressed archive storage.
#[derive(Clone, Debug)]
pub struct SkillArchiveStore {
    root: PathBuf,
}

impl SkillArchiveStore {
    /// Uses `SDKWORK_SKILLS_ARCHIVE_ROOT`, falling back to `var/skill-uploads`
    /// under the service working directory.
    pub fn from_env() -> Self {
        let root = std::env::var(ARCHIVE_STORAGE_ROOT_ENV)
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_ARCHIVE_STORAGE_ROOT));
        Self { root }
    }

    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &std::path::Path {
        &self.root
    }

    /// Stores `bytes` under their SHA-256 and returns the bare storage key.
    ///
    /// The write is atomic: the archive is written to a temporary sibling file
    /// and renamed into place, so a concurrent download never sees a partially
    /// written archive. Bytes are content-addressed, so a repeated upload of the
    /// same archive keeps one stored file.
    fn write(&self, bytes: &[u8], checksum_sha256: &str) -> Result<String, UploadError> {
        let storage_key = format!("{checksum_sha256}.zip");
        std::fs::create_dir_all(&self.root).map_err(UploadError::StorageWrite)?;
        let target = self.root.join(&storage_key);
        if target.is_file() {
            return Ok(storage_key);
        }
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or_default();
        let temporary = self.root.join(format!(
            ".{checksum_sha256}.{}.{nonce}.tmp",
            std::process::id()
        ));
        std::fs::write(&temporary, bytes).map_err(UploadError::StorageWrite)?;
        match std::fs::rename(&temporary, &target) {
            Ok(()) => Ok(storage_key),
            Err(error) => {
                let _ = std::fs::remove_file(&temporary);
                if target.is_file() {
                    Ok(storage_key)
                } else {
                    Err(UploadError::StorageWrite(error))
                }
            }
        }
    }

    fn read(&self, storage_key: &str) -> Result<Vec<u8>, UploadError> {
        if !is_valid_archive_storage_key(storage_key) {
            return Err(UploadError::StoredArchiveMissing);
        }
        match std::fs::read(self.root.join(storage_key)) {
            Ok(bytes) => Ok(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Err(UploadError::StoredArchiveMissing)
            }
            Err(error) => Err(UploadError::StorageRead(error)),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum UploadError {
    #[error("archive exceeds the {MAX_UPLOADED_ARCHIVE_BYTES} byte limit")]
    ArchiveTooLarge,
    #[error("archive payload is not valid base64")]
    InvalidBase64,
    #[error("archive is not a readable ZIP file")]
    InvalidZip,
    #[error("archive contains more than {MAX_ARCHIVE_ENTRIES} entries")]
    TooManyEntries,
    #[error("archive contains an unsafe entry path")]
    UnsafeEntry,
    #[error("archive expands beyond {MAX_EXTRACTED_BYTES} bytes")]
    ExtractsTooFar,
    #[error("archive does not contain SKILL.md at its root or in one top-level directory")]
    MissingSkillFile,
    #[error("archive contains SKILL.md in more than one top-level directory")]
    AmbiguousSkillFile,
    #[error("SKILL.md exceeds {MAX_SKILL_MD_BYTES} bytes")]
    SkillFileTooLarge,
    #[error("SKILL.md is not readable UTF-8 text")]
    InvalidSkillFile,
    #[error("SKILL.md frontmatter is not a valid YAML mapping")]
    InvalidFrontmatter,
    #[error("skill archive could not be written to local storage")]
    StorageWrite(#[source] std::io::Error),
    #[error("stored skill archive could not be read")]
    StorageRead(#[source] std::io::Error),
    #[error("stored skill archive is missing")]
    StoredArchiveMissing,
}

impl From<UploadError> for ApiProblem {
    fn from(error: UploadError) -> Self {
        let message = error.to_string();
        match error {
            // An oversized or undecodable payload is a rejected request value,
            // not a malformed ZIP; both render the identifiable 40003 code.
            UploadError::ArchiveTooLarge | UploadError::InvalidBase64 => {
                ApiProblem::invalid_parameter(message)
            }
            UploadError::StorageWrite(_)
            | UploadError::StorageRead(_)
            | UploadError::StoredArchiveMissing => ApiProblem::internal_server_error(message),
            _ => ApiProblem::bad_request(message),
        }
    }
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
            // limits above, so the task cannot run away with process memory.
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
            .get_artifact(context.tenant_id, package_id, artifact_id)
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

/// Decodes, inspects, stores, and maps one uploaded archive to a package create
/// command. Runs on a blocking worker thread.
fn prepare_upload(
    store: &SkillArchiveStore,
    body: &UploadSkillPackageCommand,
) -> Result<CreateSkillPackageCommand, UploadError> {
    // The self-service aggregate always publishes tenant visibility. The field
    // is accepted for wire compatibility and deliberately not honored, so a
    // caller cannot widen the package scope through the upload body.
    let _requested_visibility = body.visibility;
    let archive = decode_archive(&body.archive)?;
    let metadata = inspect_archive(&archive)?;
    let checksum_sha256 = sha256_hex(&archive);
    let size_bytes = u64::try_from(archive.len()).map_err(|_| UploadError::ArchiveTooLarge)?;
    let storage_key = store.write(&archive, &checksum_sha256)?;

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

fn decode_archive(encoded: &str) -> Result<Vec<u8>, UploadError> {
    let compact: String = encoded
        .chars()
        .filter(|character| !character.is_ascii_whitespace())
        .collect();
    let max_encoded = MAX_UPLOADED_ARCHIVE_BYTES
        .checked_add(2)
        .map(|value| value / 3)
        .and_then(|value| value.checked_mul(4))
        .and_then(|value| value.checked_add(4))
        .unwrap_or(u64::MAX);
    let encoded_length = u64::try_from(compact.len()).unwrap_or(u64::MAX);
    if encoded_length > max_encoded {
        return Err(UploadError::ArchiveTooLarge);
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(compact.as_bytes())
        .map_err(|_| UploadError::InvalidBase64)?;
    let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    if size == 0 {
        return Err(UploadError::InvalidBase64);
    }
    if size > MAX_UPLOADED_ARCHIVE_BYTES {
        return Err(UploadError::ArchiveTooLarge);
    }
    Ok(bytes)
}

/// Frontmatter facts used to name the package.
#[derive(Debug, Default)]
struct ArchiveMetadata {
    name: Option<String>,
    description: Option<String>,
}

fn inspect_archive(bytes: &[u8]) -> Result<ArchiveMetadata, UploadError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|_| UploadError::InvalidZip)?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(UploadError::TooManyEntries);
    }

    let mut extracted_bytes: u64 = 0;
    let mut root_skill_md: Option<usize> = None;
    // Top-level directory name -> entry index of its `SKILL.md`.
    let mut nested_skill_md: BTreeMap<String, usize> = BTreeMap::new();
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|_| UploadError::InvalidZip)?;
        let components = safe_entry_components(entry.name())?;
        extracted_bytes = extracted_bytes
            .checked_add(entry.size())
            .filter(|total| *total <= MAX_EXTRACTED_BYTES)
            .ok_or(UploadError::ExtractsTooFar)?;
        if entry.is_dir() {
            continue;
        }
        match components.as_slice() {
            [file] if file == UPLOAD_ENTRYPOINT => root_skill_md = Some(index),
            [directory, file] if file == UPLOAD_ENTRYPOINT => {
                nested_skill_md.insert(directory.clone(), index);
            }
            _ => {}
        }
    }

    let skill_md_index = match (root_skill_md, nested_skill_md.len()) {
        (Some(index), _) => index,
        (None, 1) => *nested_skill_md
            .values()
            .next()
            .ok_or(UploadError::MissingSkillFile)?,
        (None, 0) => return Err(UploadError::MissingSkillFile),
        (None, _) => return Err(UploadError::AmbiguousSkillFile),
    };

    let entry = archive
        .by_index(skill_md_index)
        .map_err(|_| UploadError::InvalidZip)?;
    if entry.size() > MAX_SKILL_MD_BYTES {
        return Err(UploadError::SkillFileTooLarge);
    }
    // The read is capped independently of the declared size, so a lying entry
    // cannot make the process decompress past the frontmatter budget.
    let mut content = Vec::new();
    entry
        .take(MAX_SKILL_MD_BYTES.saturating_add(1))
        .read_to_end(&mut content)
        .map_err(|_| UploadError::InvalidSkillFile)?;
    if u64::try_from(content.len()).unwrap_or(u64::MAX) > MAX_SKILL_MD_BYTES {
        return Err(UploadError::SkillFileTooLarge);
    }
    let content = String::from_utf8(content).map_err(|_| UploadError::InvalidSkillFile)?;
    parse_frontmatter(&content)
}

/// Normalizes one ZIP entry path into components, rejecting anything that could
/// address a path outside the archive root.
fn safe_entry_components(raw_name: &str) -> Result<Vec<String>, UploadError> {
    if raw_name.is_empty()
        || raw_name.contains('\0')
        || raw_name.contains('\\')
        || raw_name.starts_with('/')
        || raw_name.as_bytes().get(1) == Some(&b':')
    {
        return Err(UploadError::UnsafeEntry);
    }
    if raw_name.chars().any(char::is_control) {
        return Err(UploadError::UnsafeEntry);
    }
    let mut components = Vec::new();
    for component in raw_name.split('/') {
        if component.is_empty() || component == "." {
            continue;
        }
        if component == ".." {
            return Err(UploadError::UnsafeEntry);
        }
        components.push(component.to_string());
    }
    Ok(components)
}

/// Reads the YAML frontmatter mapping of `SKILL.md`.
///
/// Only `name` and `description` are consumed. A document without frontmatter
/// is valid and simply carries no metadata.
fn parse_frontmatter(content: &str) -> Result<ArchiveMetadata, UploadError> {
    let text = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut lines = text.lines();
    let Some(opening) = lines.next() else {
        return Ok(ArchiveMetadata::default());
    };
    if opening.trim() != "---" {
        return Ok(ArchiveMetadata::default());
    }
    let mut yaml = String::new();
    let mut closed = false;
    for line in lines {
        if line.trim() == "---" {
            closed = true;
            break;
        }
        yaml.push_str(line);
        yaml.push('\n');
    }
    if !closed {
        return Ok(ArchiveMetadata::default());
    }
    let value: serde_yaml::Value =
        serde_yaml::from_str(&yaml).map_err(|_| UploadError::InvalidFrontmatter)?;
    let Some(mapping) = value.as_mapping() else {
        return Ok(ArchiveMetadata::default());
    };
    let name = mapping
        .get("name")
        .and_then(serde_yaml::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let description = mapping
        .get("description")
        .and_then(serde_yaml::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    Ok(ArchiveMetadata { name, description })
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

/// Base name of the uploaded file without a `.zip` extension.
fn archive_file_stem(file_name: &str) -> String {
    let normalized = file_name.trim().replace('\\', "/");
    let base = normalized.rsplit('/').next().unwrap_or("").trim();
    if base.to_ascii_lowercase().ends_with(".zip") {
        base[..base.len() - 4].trim().to_string()
    } else {
        base.to_string()
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

#[cfg(test)]
pub(crate) fn skill_slug_for_test(name: &str, checksum_sha256: &str) -> String {
    resolve_skill_slug(name, checksum_sha256)
}
