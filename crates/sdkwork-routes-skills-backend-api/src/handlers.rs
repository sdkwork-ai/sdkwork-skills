use std::sync::Arc;

use axum::{
    extract::{Extension, Path, Query, State},
    response::Response,
    Json,
};
use sdkwork_intelligence_skills_service::{
    SkillsRepository, SkillsService, UpsertFeaturedShelfCommand,
};
use sdkwork_routes_skills_common::{
    create_artifact, create_capability, create_category, create_skill_package, delete_category,
    delete_featured_shelf as delete_featured_shelf_op, delete_skill_package,
    ensure_uploaded_archive_stored, finish_api_json, finish_created_api_json, finish_no_content,
    get_capability, get_category, get_skill_package,
    import_public_category as import_public_category_op,
    import_public_featured_shelf as import_public_featured_shelf_op, import_public_skill_package,
    list_artifacts, list_capabilities, list_categories, list_featured_shelves_admin,
    list_hub_skills_admin, list_public_categories, list_public_featured_shelves,
    list_public_skill_publications, list_public_skills, list_skill_packages, move_category,
    ok_json, parse_resource_id, prepare_stored_archive, publish_public_skill_package,
    set_skill_categories_status, set_skill_packages_status, summarize_skill_packages,
    unpublish_public_skill_package, update_capability, update_category, update_skill_artifact,
    update_skill_package, upsert_featured_shelf as upsert_featured_shelf_op, ApiProblem,
    CreateSkillArtifactCommand, CreateSkillCapabilityCommand, CreateSkillCategoryCommand,
    CreateSkillPackageCommand, FeaturedShelfListQuery, MoveSkillCategoryCommand, SdkWorkListQuery,
    SetSkillCategoriesStatusCommand, SetSkillPackagesStatusCommand, SkillArchiveStore,
    SkillCategoryListQuery, SkillPackageSummaryQuery, UpdateSkillArtifactCommand,
    UpdateSkillCapabilityCommand, UpdateSkillCategoryCommand, UpdateSkillPackageCommand,
    UpdateVisibilityPolicyCommand, UploadSkillArchiveCommand, UploadedSkillArchive,
};
use sdkwork_routes_skills_common::{get_visibility_policy as get_visibility_policy_op, mapper::apply_artifact_update, update_visibility_policy as update_visibility_policy_op};
use sdkwork_skills_contract::{normalize_allowed_role_codes, SkillCategoryType};
use sdkwork_web_core::WebRequestContext;

use crate::mapper::{artifact_record, capability_record, category_record, package_aggregate};
use crate::SkillsBackendRequestContext;

#[derive(Clone)]
pub struct BackendState<R: SkillsRepository> {
    pub service: Arc<SkillsService<R>>,
    /// Content-addressed store shared with the App API archive upload, so an
    /// archive stored here can be downloaded there and vice versa.
    pub archive_store: Arc<SkillArchiveStore>,
}

fn ensure_package_scope(
    context: &SkillsBackendRequestContext,
    organization_id: u64,
) -> Result<(), ApiProblem> {
    if organization_id == context.organization_id {
        Ok(())
    } else {
        Err(ApiProblem::organization_access_denied(
            "skill package is outside the active organization scope",
        ))
    }
}

fn ensure_owned_definition(
    context: &SkillsBackendRequestContext,
    tenant_id: u64,
    organization_id: u64,
    resource: &str,
) -> Result<(), ApiProblem> {
    if tenant_id != context.tenant_id {
        Err(ApiProblem::tenant_access_denied(format!(
            "{resource} belongs to another tenant"
        )))
    } else if organization_id != context.organization_id {
        Err(ApiProblem::organization_access_denied(format!(
            "{resource} is inherited or outside the active organization scope"
        )))
    } else {
        Ok(())
    }
}

pub(crate) async fn list_skills<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Query(query): Query<SdkWorkListQuery>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        list_hub_skills_admin(
            state.service.as_ref(),
            context.tenant_id,
            context.organization_id,
            context.operator_id,
            &query,
        )
        .await,
    )
}

pub(crate) async fn list_public_market_skills<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Query(query): Query<SdkWorkListQuery>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        list_public_skills(
            state.service.as_ref(),
            context.tenant_id,
            context.operator_id,
            &query,
        )
        .await,
    )
}

pub(crate) async fn import_public_skill<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path(package_id): Path<String>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let package_id = parse_resource_id(&package_id, "packageId")?;
            import_public_skill_package(
                state.service.as_ref(),
                context.tenant_id,
                context.organization_id,
                context.operator_id,
                package_id,
            )
            .await
        }
        .await,
    )
}

pub(crate) async fn publish_public_skill<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path(package_id): Path<String>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let package_id = parse_resource_id(&package_id, "packageId")?;
            publish_public_skill_package(
                state.service.as_ref(),
                context.tenant_id,
                context.organization_id,
                context.operator_id,
                package_id,
            )
            .await
        }
        .await,
    )
}

pub(crate) async fn unpublish_public_skill<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path(package_id): Path<String>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let package_id = parse_resource_id(&package_id, "packageId")?;
            ok_json(
                unpublish_public_skill_package(
                    state.service.as_ref(),
                    context.tenant_id,
                    context.organization_id,
                    package_id,
                )
                .await?,
            )
        }
        .await,
    )
}

pub(crate) async fn list_public_market_skill_publications<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Query(query): Query<SdkWorkListQuery>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        list_public_skill_publications(
            state.service.as_ref(),
            context.tenant_id,
            context.organization_id,
            &query,
        )
        .await,
    )
}

pub(crate) async fn get_visibility_policy<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        get_visibility_policy_op(
            state.service.as_ref(),
            context.tenant_id,
            context.organization_id,
        )
        .await,
    )
}

pub(crate) async fn update_visibility_policy<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Json(body): Json<UpdateVisibilityPolicyCommand>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        update_visibility_policy_op(
            state.service.as_ref(),
            context.tenant_id,
            context.organization_id,
            &body,
            context.operator_id,
        )
        .await,
    )
}

pub(crate) async fn list_packages<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Query(query): Query<SdkWorkListQuery>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        list_skill_packages(
            state.service.as_ref(),
            context.tenant_id,
            context.organization_id,
            &query,
        )
        .await,
    )
}

pub(crate) async fn summarize_packages<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Query(query): Query<SkillPackageSummaryQuery>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        summarize_skill_packages(
            state.service.as_ref(),
            context.tenant_id,
            context.organization_id,
            &query,
        )
        .await,
    )
}

pub(crate) async fn retrieve_package<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path(package_id): Path<String>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let package_id = parse_resource_id(&package_id, "packageId")?;
            let data = get_skill_package(
                state.service.as_ref(),
                context.tenant_id,
                context.organization_id,
                package_id,
            )
            .await?;
            ensure_package_scope(&context, data.item.organization_id)?;
            Ok(data)
        }
        .await,
    )
}

pub(crate) async fn create_package<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Json(body): Json<CreateSkillPackageCommand>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    let (package, initial_artifact) = package_aggregate(
        context.tenant_id,
        context.organization_id,
        context.operator_id,
        body,
    );
    // An upload source must reference bytes this service actually stored via
    // `skillPackages.uploadArchive`; a typed checksum alone is a phantom.
    if let Err(problem) =
        ensure_uploaded_archive_stored(state.archive_store.as_ref(), &initial_artifact.source)
    {
        return problem.into_response_for(&ctx);
    }
    finish_created_api_json(
        &ctx,
        create_skill_package(state.service.as_ref(), package, initial_artifact).await,
    )
}

pub(crate) async fn update_package<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path(package_id): Path<String>,
    Json(body): Json<UpdateSkillPackageCommand>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let package_id = parse_resource_id(&package_id, "packageId")?;
            let mut record = state
                .service
                .get_skill_package(context.tenant_id, context.organization_id, package_id)
                .await
                .map_err(ApiProblem::from)?;
            ensure_package_scope(&context, record.organization_id)?;
            record.version = body.version;
            if let Some(value) = body.display_name {
                record.display_name = value;
            }
            body.summary.apply_to(&mut record.summary);
            body.description.apply_to(&mut record.description);
            if let Some(value) = body.categories {
                record.categories = value;
            }
            if let Some(value) = body.tags {
                record.tags = value;
            }
            if let Some(value) = body.allowed_role_codes {
                record.allowed_role_codes = normalize_allowed_role_codes(&value);
            }
            if let Some(value) = body.cover_ref {
                record.cover_ref = value.trim().to_string();
            }
            if let Some(value) = body.screenshot_refs {
                record.screenshot_refs = value
                    .iter()
                    .map(|reference| reference.trim().to_string())
                    .collect();
            }
            if let Some(value) = body.status {
                record.status = value;
            }
            if let Some(value) = body.visibility {
                record.visibility = value;
            }
            if let Some(value) = body.featured {
                record.featured = value;
            }
            if let Some(value) = body.sort_weight {
                record.sort_weight = value;
            }
            update_skill_package(state.service.as_ref(), record).await
        }
        .await,
    )
}

pub(crate) async fn set_package_status_bulk<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Json(body): Json<SetSkillPackagesStatusCommand>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        set_skill_packages_status(
            state.service.as_ref(),
            context.tenant_id,
            context.organization_id,
            body.status,
        )
        .await,
    )
}

pub(crate) async fn set_category_status_bulk<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Json(body): Json<SetSkillCategoriesStatusCommand>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        set_skill_categories_status(
            state.service.as_ref(),
            context.tenant_id,
            context.organization_id,
            body.category_type.as_ref().map(|kind| kind.as_str()),
            body.status,
        )
        .await,
    )
}

pub(crate) async fn delete_package<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path(package_id): Path<String>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_no_content(
        &ctx,
        async {
            let package_id = parse_resource_id(&package_id, "packageId")?;
            let package = state
                .service
                .get_skill_package(context.tenant_id, context.organization_id, package_id)
                .await
                .map_err(ApiProblem::from)?;
            ensure_package_scope(&context, package.organization_id)?;
            delete_skill_package(
                state.service.as_ref(),
                context.tenant_id,
                context.organization_id,
                package_id,
            )
            .await
        }
        .await,
    )
}

#[cfg(test)]
mod scope_guard_tests {
    use super::{ensure_owned_definition, ensure_package_scope};
    use crate::SkillsBackendRequestContext;

    #[test]
    fn wrong_organization_and_inherited_definitions_are_rejected() {
        let context = SkillsBackendRequestContext {
            tenant_id: 100_001,
            organization_id: 42,
            operator_id: 7,
        };
        assert!(ensure_package_scope(&context, 42).is_ok());
        assert!(ensure_package_scope(&context, 0).is_err());
        assert!(ensure_package_scope(&context, 43).is_err());

        assert!(ensure_owned_definition(&context, 100_001, 42, "skill category").is_ok());
        let inherited = ensure_owned_definition(&context, 100_001, 0, "skill category")
            .expect_err("an organization login must not mutate an inherited category");
        assert!(format!("{inherited:?}").contains("OrganizationAccessDenied"));
        let foreign = ensure_owned_definition(&context, 100_001, 43, "skill category")
            .expect_err("another organization's definition must be denied");
        assert!(format!("{foreign:?}").contains("OrganizationAccessDenied"));
        let tenant = ensure_owned_definition(&context, 100_002, 42, "skill category")
            .expect_err("another tenant's definition must be denied");
        assert!(format!("{tenant:?}").contains("TenantAccessDenied"));

        let tenant_context = SkillsBackendRequestContext {
            tenant_id: 100_001,
            organization_id: 0,
            operator_id: 7,
        };
        assert!(ensure_owned_definition(&tenant_context, 100_001, 0, "skill category").is_ok());
        let organization_package = ensure_package_scope(&tenant_context, 42)
            .expect_err("a TENANT login must not mutate an organization package");
        assert!(format!("{organization_package:?}").contains("OrganizationAccessDenied"));
        let cross_scope = ensure_owned_definition(&tenant_context, 100_001, 42, "skill category")
            .expect_err("a TENANT login must not mutate an organization definition");
        assert!(format!("{cross_scope:?}").contains("OrganizationAccessDenied"));
    }
}

pub(crate) async fn list_package_artifacts<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path(package_id): Path<String>,
    Query(query): Query<SdkWorkListQuery>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let package_id = parse_resource_id(&package_id, "packageId")?;
            let package = state
                .service
                .get_skill_package(context.tenant_id, context.organization_id, package_id)
                .await
                .map_err(ApiProblem::from)?;
            ensure_package_scope(&context, package.organization_id)?;
            list_artifacts(
                state.service.as_ref(),
                context.tenant_id,
                context.organization_id,
                package_id,
                &query,
            )
            .await
        }
        .await,
    )
}

pub(crate) async fn create_package_artifact<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path(package_id): Path<String>,
    Json(body): Json<CreateSkillArtifactCommand>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_created_api_json(
        &ctx,
        async {
            let package_id = parse_resource_id(&package_id, "packageId")?;
            let package = state
                .service
                .get_skill_package(context.tenant_id, context.organization_id, package_id)
                .await
                .map_err(ApiProblem::from)?;
            ensure_package_scope(&context, package.organization_id)?;
            ensure_uploaded_archive_stored(state.archive_store.as_ref(), &body.source)?;
            create_artifact(
                state.service.as_ref(),
                context.tenant_id,
                context.organization_id,
                artifact_record(context.tenant_id, package_id, body),
            )
            .await
        }
        .await,
    )
}

pub(crate) async fn update_package_artifact<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path((package_id, artifact_id)): Path<(String, String)>,
    Json(body): Json<UpdateSkillArtifactCommand>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let package_id = parse_resource_id(&package_id, "packageId")?;
            let artifact_id = parse_resource_id(&artifact_id, "artifactId")?;
            let package = state
                .service
                .get_skill_package(context.tenant_id, context.organization_id, package_id)
                .await
                .map_err(ApiProblem::from)?;
            ensure_package_scope(&context, package.organization_id)?;
            let mut artifact = state
                .service
                .get_artifact(
                    context.tenant_id,
                    context.organization_id,
                    package_id,
                    artifact_id,
                )
                .await
                .map_err(ApiProblem::from)?;
            if let Some(source) = body.source.as_ref() {
                ensure_uploaded_archive_stored(state.archive_store.as_ref(), source)?;
            }
            apply_artifact_update(&mut artifact, body);
            update_skill_artifact(
                state.service.as_ref(),
                context.tenant_id,
                context.organization_id,
                artifact,
            )
            .await
        }
        .await,
    )
}

/// `POST /backend/v3/api/skill_packages/upload_archive`
///
/// Stores one ZIP archive and answers with its verified descriptor
/// (content-addressed storage key, SHA-256, byte size, detected `SKILL.md`
/// path, and frontmatter name/description). No package or artifact row is
/// created: the admin form attaches the descriptor to the package it creates
/// with `skillPackages.create`, so an abandoned form leaves only a reusable,
/// deduplicated stored object.
pub(crate) async fn upload_package_archive<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(_context): Extension<SkillsBackendRequestContext>,
    Json(body): Json<UploadSkillArchiveCommand>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    let store = state.archive_store.clone();
    let file_name = body.file_name.clone();
    // Decoding, ZIP inspection, and the local write are blocking local work,
    // kept off the request executor under the same archive bounds the App API
    // upload enforces.
    let stored =
        tokio::task::spawn_blocking(move || prepare_stored_archive(store.as_ref(), &body.archive))
            .await
            .map_err(|error| {
                ApiProblem::internal_server_error(format!(
                    "skill archive preparation task failed: {error}"
                ))
            });
    let result = match stored {
        Ok(Ok(stored)) => Ok(UploadedSkillArchive::from((file_name.as_str(), stored))),
        Ok(Err(error)) => Err(ApiProblem::from(error)),
        Err(problem) => Err(problem),
    };
    // The operation is a command on the package collection, not a resource
    // creation: the contract answers 200 with the stored-archive descriptor.
    finish_api_json(&ctx, result)
}

pub(crate) async fn list_skill_categories<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Query(query): Query<SkillCategoryListQuery>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    let category_type = query
        .category_type
        .unwrap_or(SkillCategoryType::SkillMarket);
    finish_api_json(
        &ctx,
        async {
            let status = query.pagination.category_status_filter()?;
            list_categories(
                state.service.as_ref(),
                context.tenant_id,
                context.organization_id,
                category_type.as_str(),
                // The admin list keeps hidden and inactive categories so operators
                // can manage them; the end-user catalog filters them out.
                false,
                status,
                &query.pagination,
            )
            .await
        }
        .await,
    )
}

pub(crate) async fn list_public_market_categories<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Query(query): Query<SkillCategoryListQuery>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    let category_type = query
        .category_type
        .unwrap_or(SkillCategoryType::SkillMarket);
    finish_api_json(
        &ctx,
        async {
            let status = query.pagination.category_status_filter()?;
            list_public_categories(
                state.service.as_ref(),
                context.tenant_id,
                category_type.as_str(),
                false,
                status,
                &query.pagination,
            )
            .await
        }
        .await,
    )
}

pub(crate) async fn import_public_category<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path(category_id): Path<String>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let category_id = parse_resource_id(&category_id, "categoryId")?;
            import_public_category_op(
                state.service.as_ref(),
                context.tenant_id,
                context.organization_id,
                category_id,
            )
            .await
        }
        .await,
    )
}

pub(crate) async fn retrieve_category<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path(category_id): Path<String>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let category_id = parse_resource_id(&category_id, "categoryId")?;
            get_category(
                state.service.as_ref(),
                context.tenant_id,
                context.organization_id,
                category_id,
            )
            .await
        }
        .await,
    )
}

pub(crate) async fn create_skill_category<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Json(body): Json<CreateSkillCategoryCommand>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_created_api_json(
        &ctx,
        create_category(state.service.as_ref(), category_record(&context, body)).await,
    )
}

pub(crate) async fn update_skill_category<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path(category_id): Path<String>,
    Json(body): Json<UpdateSkillCategoryCommand>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let category_id = parse_resource_id(&category_id, "categoryId")?;
            let mut record = state
                .service
                .get_category(context.tenant_id, context.organization_id, category_id)
                .await
                .map_err(ApiProblem::from)?;
            ensure_owned_definition(
                &context,
                record.tenant_id,
                record.organization_id,
                "skill category",
            )?;
            record.version = body.version;
            if let Some(value) = body.name {
                record.name = value;
            }
            body.description.apply_to(&mut record.description);
            body.parent_id.apply_to(&mut record.parent_id);
            body.icon_ref.apply_to(&mut record.icon_ref);
            if let Some(value) = body.tags {
                record.tags = value;
            }
            if let Some(value) = body.attributes {
                record.attributes = value;
            }
            if let Some(value) = body.sort_weight {
                record.sort_weight = value;
            }
            if let Some(value) = body.permission_code {
                record.permission_code = value;
            }
            if let Some(value) = body.visible {
                record.visible = value;
            }
            if let Some(value) = body.status {
                record.status = value;
            }
            update_category(state.service.as_ref(), record).await
        }
        .await,
    )
}

pub(crate) async fn delete_skill_category<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path(category_id): Path<String>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_no_content(
        &ctx,
        async {
            let category_id = parse_resource_id(&category_id, "categoryId")?;
            let record = state
                .service
                .get_category(context.tenant_id, context.organization_id, category_id)
                .await
                .map_err(ApiProblem::from)?;
            ensure_owned_definition(
                &context,
                record.tenant_id,
                record.organization_id,
                "skill category",
            )?;
            delete_category(
                state.service.as_ref(),
                context.tenant_id,
                context.organization_id,
                category_id,
            )
            .await?;
            Ok(())
        }
        .await,
    )
}

pub(crate) async fn move_skill_category<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path(category_id): Path<String>,
    Json(body): Json<MoveSkillCategoryCommand>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let category_id = parse_resource_id(&category_id, "categoryId")?;
            let record = state
                .service
                .get_category(context.tenant_id, context.organization_id, category_id)
                .await
                .map_err(ApiProblem::from)?;
            ensure_owned_definition(
                &context,
                record.tenant_id,
                record.organization_id,
                "skill category",
            )?;
            move_category(
                state.service.as_ref(),
                context.tenant_id,
                context.organization_id,
                category_id,
                body.direction,
            )
            .await
        }
        .await,
    )
}

pub(crate) async fn list_skill_capabilities<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Query(query): Query<SdkWorkListQuery>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        list_capabilities(
            state.service.as_ref(),
            context.tenant_id,
            context.organization_id,
            &query,
        )
        .await,
    )
}

pub(crate) async fn retrieve_capability<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path(capability_id): Path<String>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let capability_id = parse_resource_id(&capability_id, "capabilityId")?;
            get_capability(
                state.service.as_ref(),
                context.tenant_id,
                context.organization_id,
                capability_id,
            )
            .await
        }
        .await,
    )
}

pub(crate) async fn create_skill_capability<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Json(body): Json<CreateSkillCapabilityCommand>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_created_api_json(
        &ctx,
        create_capability(state.service.as_ref(), capability_record(&context, body)).await,
    )
}

pub(crate) async fn update_skill_capability<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path(capability_id): Path<String>,
    Json(body): Json<UpdateSkillCapabilityCommand>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let capability_id = parse_resource_id(&capability_id, "capabilityId")?;
            let mut record = state
                .service
                .get_capability(context.tenant_id, context.organization_id, capability_id)
                .await
                .map_err(ApiProblem::from)?;
            ensure_owned_definition(
                &context,
                record.tenant_id,
                record.organization_id,
                "skill capability",
            )?;
            record.version = body.version;
            if let Some(value) = body.display_name {
                record.display_name = value;
            }
            body.description.apply_to(&mut record.description);
            if let Some(value) = body.risk_level {
                record.risk_level = value;
            }
            if let Some(value) = body.status {
                record.status = value;
            }
            update_capability(state.service.as_ref(), record).await
        }
        .await,
    )
}

/// The only catalog scope this backend exposes: skill curation.
const FEATURED_SKILL_SCOPE: &str = "skill";

/// Resolve the requested featured scope to this catalog's scope.
///
/// The admin route is namespaced under `skills` and carries `{scope}` so this
/// service owns the Skill store only; another catalog's scope is a caller
/// mistake rather than an empty shelf.
fn featured_skill_scope(scope: Option<&str>) -> Result<&'static str, ApiProblem> {
    match scope.map(str::trim).filter(|value| !value.is_empty()) {
        None => Ok(FEATURED_SKILL_SCOPE),
        Some(value) if value == FEATURED_SKILL_SCOPE => Ok(FEATURED_SKILL_SCOPE),
        Some(value) => Err(ApiProblem::bad_request(format!(
            "unsupported featured scope for the Skill catalog: {value}; expected {FEATURED_SKILL_SCOPE}"
        ))),
    }
}

pub(crate) async fn list_featured_shelves<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Query(query): Query<FeaturedShelfListQuery>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let scope = featured_skill_scope(query.scope.as_deref())?;
            list_featured_shelves_admin(
                state.service.as_ref(),
                context.tenant_id,
                context.organization_id,
                scope,
                &query.pagination,
            )
            .await
        }
        .await,
    )
}

pub(crate) async fn list_public_market_featured_shelves<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Query(query): Query<FeaturedShelfListQuery>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let scope = featured_skill_scope(query.scope.as_deref())?;
            list_public_featured_shelves(
                state.service.as_ref(),
                context.tenant_id,
                scope,
                &query.pagination,
            )
            .await
        }
        .await,
    )
}

pub(crate) async fn import_public_featured_shelf<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path(shelf_code): Path<String>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            import_public_featured_shelf_op(
                state.service.as_ref(),
                context.tenant_id,
                context.organization_id,
                context.operator_id,
                "skill",
                &shelf_code,
            )
            .await
        }
        .await,
    )
}

pub(crate) async fn upsert_featured_shelf<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path((scope, shelf_code)): Path<(String, String)>,
    Json(mut body): Json<UpsertFeaturedShelfCommand>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let scope = featured_skill_scope(Some(scope.as_str()))?;
            // The path names the shelf, so the body cannot redirect the write to
            // another one: when the body repeats either field, they must agree.
            if !body.scope.trim().is_empty() && body.scope.trim() != scope {
                return Err(ApiProblem::bad_request(
                    "scope in the body must match the path".to_string(),
                ));
            }
            if body.shelf_code.trim().is_empty() {
                body.shelf_code = shelf_code.clone();
            } else if body.shelf_code.trim() != shelf_code {
                return Err(ApiProblem::bad_request(
                    "shelfCode in the body must match the path".to_string(),
                ));
            }
            body.scope = scope.to_string();
            body.shelf_code = shelf_code;
            upsert_featured_shelf_op(
                state.service.as_ref(),
                context.tenant_id,
                context.organization_id,
                context.operator_id,
                body,
            )
            .await
        }
        .await,
    )
}

pub(crate) async fn delete_featured_shelf<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path((scope, shelf_code)): Path<(String, String)>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_no_content(
        &ctx,
        async {
            let scope = featured_skill_scope(Some(scope.as_str()))?;
            delete_featured_shelf_op(
                state.service.as_ref(),
                context.tenant_id,
                context.organization_id,
                scope,
                shelf_code.as_str(),
            )
            .await?;
            Ok(())
        }
        .await,
    )
}
