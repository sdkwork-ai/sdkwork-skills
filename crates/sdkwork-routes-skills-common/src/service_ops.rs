use sdkwork_intelligence_skills_service::{
    FeaturedShelfAdminRecord, SkillsRepository, SkillsService, SkillsServiceError,
    UpsertFeaturedShelfCommand,
};
use sdkwork_featured_contract::FeaturedShelfRecord;
use sdkwork_skills_contract::{
    SkillArtifactRecord, SkillCapabilityRecord, SkillCategoryRecord, SkillInstallationRecord,
    SkillLifecycleStatus, SkillPackageRecord, SkillRecord, VisibilityPolicyRecord,
};
use sdkwork_utils_rust::{
    offset_list_page_data, PageInfo, PageMode, SdkWorkCommandData, SdkWorkPageData,
    SdkWorkResourceData,
};
use sdkwork_utils_rust::data_visibility::{
    VisibilityFilter, VisibilityPolicy, VisibilityPolicyCache, VisibilityViewer,
};
use std::sync::OnceLock;

use crate::commands::UpdateVisibilityPolicyCommand;
use crate::list_query::SdkWorkListQuery;
use crate::response::{item_data, ApiProblem, ApiResult};

/// Consumer policy lookups are read-mostly; one entry per tenant.
fn visibility_policy_cache() -> &'static VisibilityPolicyCache {
    static POLICY_CACHE: OnceLock<VisibilityPolicyCache> = OnceLock::new();
    POLICY_CACHE.get_or_init(|| VisibilityPolicyCache::new(30, 4096))
}

impl From<SkillsServiceError> for ApiProblem {
    fn from(error: SkillsServiceError) -> Self {
        match error {
            SkillsServiceError::NotFound(message) => ApiProblem::not_found(message),
            SkillsServiceError::InvalidArgument(message) => ApiProblem::bad_request(message),
            SkillsServiceError::Conflict(message) => ApiProblem::conflict(message),
            SkillsServiceError::Repository(message) => ApiProblem::internal_server_error(message),
        }
    }
}

pub fn parse_resource_id(value: &str, resource: &str) -> ApiResult<u64> {
    value
        .parse::<u64>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or_else(|| {
            ApiProblem::bad_request(format!("{resource} must be a positive Snowflake id"))
        })
}

/// Loads the tenant policy and pairs it with the authenticated viewer's roles.
///
/// Every consumer catalog operation funnels through this helper, so no handler
/// can accidentally apply grants without the policy switch (or vice versa).
pub async fn catalog_visibility<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    viewer_role_codes: &[String],
) -> ApiResult<VisibilityFilter> {
    let cache = visibility_policy_cache();
    let policy = match cache.get("skills", tenant_id) {
        Some(policy) => policy,
        None => {
            let record = service.get_visibility_policy(tenant_id).await?;
            let policy = VisibilityPolicy {
                role_restriction_enabled: record.role_restriction_enabled,
                version: record.version,
            };
            cache.insert("skills", tenant_id, policy.clone());
            policy
        }
    };
    Ok(VisibilityFilter::new(
        &policy,
        VisibilityViewer::new(viewer_role_codes.iter().cloned()),
    ))
}

pub async fn list_hub_skills<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    query: &SdkWorkListQuery,
    viewer_role_codes: &[String],
) -> ApiResult<SdkWorkPageData<SkillRecord>> {
    query.validate()?;
    let params = query.offset_params()?;
    let filter = query.catalog_filter();
    let visibility = catalog_visibility(service, tenant_id, viewer_role_codes).await?;
    let (items, total) = service
        .list_hub_skills_page(
            tenant_id,
            organization_id,
            user_id,
            params,
            query.search_keyword(),
            &filter,
            &visibility,
        )
        .await?;
    Ok(offset_list_page_data(items, total, params))
}

/// Backend-admin hub listing: a management view that ignores the tenant's
/// role-restriction policy. Operators must see every row to govern it.
pub async fn list_hub_skills_admin<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<SkillRecord>> {
    query.validate()?;
    let params = query.offset_params()?;
    let filter = query.catalog_filter();
    let visibility =
        VisibilityFilter::new(&VisibilityPolicy::all_roles(), VisibilityViewer::default());
    let (items, total) = service
        .list_hub_skills_page(
            tenant_id,
            organization_id,
            user_id,
            params,
            query.search_keyword(),
            &filter,
            &visibility,
        )
        .await?;
    Ok(offset_list_page_data(items, total, params))
}

pub async fn get_skill<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    skill_key: &str,
    viewer_role_codes: &[String],
) -> ApiResult<SdkWorkResourceData<SkillRecord>> {
    let visibility = catalog_visibility(service, tenant_id, viewer_role_codes).await?;
    Ok(item_data(
        service
            .get_skill(tenant_id, organization_id, user_id, skill_key, &visibility)
            .await?,
    ))
}

pub async fn list_skill_packages<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<SkillPackageRecord>> {
    query.validate()?;
    let lifecycle_status = query.lifecycle_status_filter()?;
    let params = query.offset_params()?;
    let filter = query.catalog_filter();
    let (items, total) = service
        .list_skill_packages_page(
            tenant_id,
            params,
            query.search_keyword(),
            &filter,
            lifecycle_status,
        )
        .await?;
    Ok(offset_list_page_data(items, total, params))
}

pub async fn list_owned_skill_packages<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    owner_user_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<SkillPackageRecord>> {
    query.validate()?;
    let params = query.offset_params()?;
    let (items, total) = service
        .list_owned_skill_packages_page(tenant_id, owner_user_id, params, query.search_keyword())
        .await?;
    Ok(offset_list_page_data(items, total, params))
}

pub async fn get_skill_package<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    package_id: u64,
) -> ApiResult<SdkWorkResourceData<SkillPackageRecord>> {
    Ok(item_data(
        service.get_skill_package(tenant_id, package_id).await?,
    ))
}

pub async fn list_marketplace_skill_packages<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    query: &SdkWorkListQuery,
    viewer_role_codes: &[String],
) -> ApiResult<SdkWorkPageData<SkillPackageRecord>> {
    query.validate()?;
    let params = query.offset_params()?;
    let filter = query.catalog_filter();
    let visibility = catalog_visibility(service, tenant_id, viewer_role_codes).await?;
    let (items, total) = service
        .list_marketplace_skill_packages_page(
            tenant_id,
            organization_id,
            user_id,
            params,
            query.search_keyword(),
            &filter,
            &visibility,
        )
        .await?;
    Ok(offset_list_page_data(items, total, params))
}

pub async fn get_marketplace_skill_package<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    package_id: u64,
    viewer_role_codes: &[String],
) -> ApiResult<SdkWorkResourceData<SkillPackageRecord>> {
    let visibility = catalog_visibility(service, tenant_id, viewer_role_codes).await?;
    Ok(item_data(
        service
            .get_marketplace_skill_package(
                tenant_id,
                organization_id,
                user_id,
                package_id,
                &visibility,
            )
            .await?,
    ))
}

/// Assert that the parent skill package is catalog-visible to the caller before
/// serving or mutating a package-scoped sub-resource.
///
/// The marketplace read is the single visibility authority (package status and
/// the visibility matrix), so sub-resources reuse it instead of restating that
/// SQL against their own tables. A package that is missing, soft-deleted,
/// not published, in another tenant, or hidden by the visibility matrix all
/// collapse to the same `404` the package retrieve operation returns; the
/// caller cannot distinguish "invisible" from "absent".
pub async fn ensure_app_package_visible<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    package_id: u64,
    viewer_role_codes: &[String],
) -> ApiResult<()> {
    let visibility = catalog_visibility(service, tenant_id, viewer_role_codes).await?;
    service
        .get_marketplace_skill_package(
            tenant_id,
            organization_id,
            user_id,
            package_id,
            &visibility,
        )
        .await
        .map(|_package| ())
        .map_err(|error| match error {
            SkillsServiceError::NotFound(message) => ApiProblem::not_found(message),
            other => ApiProblem::from(other),
        })
}

pub async fn create_skill_package<R: SkillsRepository>(
    service: &SkillsService<R>,
    package: SkillPackageRecord,
    initial_artifact: SkillArtifactRecord,
) -> ApiResult<SdkWorkResourceData<SkillPackageRecord>> {
    Ok(item_data(
        service
            .create_skill_package(package, initial_artifact)
            .await?,
    ))
}

pub async fn update_skill_package<R: SkillsRepository>(
    service: &SkillsService<R>,
    package: SkillPackageRecord,
) -> ApiResult<SdkWorkResourceData<SkillPackageRecord>> {
    Ok(item_data(service.update_skill_package(package).await?))
}

pub async fn delete_skill_package<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    package_id: u64,
) -> ApiResult<()> {
    service.delete_skill_package(tenant_id, package_id).await?;
    Ok(())
}

/// Outcome of a tenant-wide bulk status flip: how many rows moved, from
/// which status, to which status. `updated_count = 0` means the tenant had
/// nothing at the source status (the command is idempotent by construction).
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkSetStatusResult {
    pub updated_count: u64,
    pub source_status: SkillLifecycleStatus,
    pub target_status: SkillLifecycleStatus,
}

fn bulk_package_result(
    target_status: SkillLifecycleStatus,
    updated_count: u64,
) -> ApiResult<BulkSetStatusResult> {
    let source_status = target_status.bulk_source_status().ok_or_else(|| {
        ApiProblem::bad_request("target status must be active or disabled")
    })?;
    Ok(BulkSetStatusResult {
        updated_count,
        source_status,
        target_status,
    })
}

/// Tenant-wide bulk package enable/disable in one store transaction.
pub async fn set_skill_packages_status<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    target_status: SkillLifecycleStatus,
) -> ApiResult<BulkSetStatusResult> {
    let updated_count = service
        .set_skill_packages_status(tenant_id, target_status)
        .await?;
    bulk_package_result(target_status, updated_count)
}

/// Tenant-wide bulk category enable/disable, scoped to the caller's tenant
/// and (when named) one category type. Status values are the stored codes:
/// `1` enables, `0` disables.
pub async fn set_skill_categories_status<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    category_type: Option<&str>,
    target_status: i16,
) -> ApiResult<BulkSetStatusResult> {
    let updated_count = service
        .set_skill_categories_status(tenant_id, category_type, target_status)
        .await?;
    let (source_status, target) = match target_status {
        1 => (SkillLifecycleStatus::Disabled, SkillLifecycleStatus::Active),
        0 => (SkillLifecycleStatus::Active, SkillLifecycleStatus::Disabled),
        _ => {
            return Err(ApiProblem::bad_request(
                "target status must be 0 (disabled) or 1 (active)",
            ));
        }
    };
    Ok(BulkSetStatusResult {
        updated_count,
        source_status,
        target_status: target,
    })
}

/// Curated shelves of one catalog scope.
///
/// A shelf is a single placement or a collection, and its members are package
/// keys this catalog resolves, so the payload carries curation only.
pub async fn list_featured_shelves<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    scope: &str,
) -> ApiResult<SdkWorkPageData<FeaturedShelfRecord>> {
    let shelves = service.list_featured_shelves(tenant_id, scope).await?;
    let total = shelves.len() as i64;
    let page_size = i32::try_from(total.max(1)).unwrap_or(i32::MAX);
    Ok(SdkWorkPageData {
        items: shelves,
        page_info: PageInfo {
            mode: PageMode::Offset,
            page: Some(1),
            page_size: Some(page_size),
            total_items: Some(total.to_string()),
            total_pages: Some(if total == 0 { 0 } else { 1 }),
            next_cursor: None,
            has_more: Some(false),
        },
    })
}

/// Curated shelves plus the governance columns the Admin surface edits.
///
/// The curated list is small, so the catalog filters and pages it in memory after
/// one store read. The page info still reports the honest total, which is what
/// the Admin table renders.
pub async fn list_featured_shelves_admin<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    scope: &str,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<FeaturedShelfAdminRecord>> {
    query.validate()?;
    let params = query.offset_params()?;
    let mut shelves = service
        .list_featured_shelves_admin(tenant_id, scope)
        .await?;
    if let Some(keyword) = query.search_keyword() {
        let keyword = keyword.to_lowercase();
        shelves.retain(|record| {
            record.shelf.title.to_lowercase().contains(&keyword)
                || record.shelf.shelf_code.to_lowercase().contains(&keyword)
                || record
                    .shelf
                    .description
                    .as_deref()
                    .is_some_and(|description| description.to_lowercase().contains(&keyword))
        });
    }
    let total = i64::try_from(shelves.len()).unwrap_or(i64::MAX);
    let offset = usize::try_from(params.offset).unwrap_or(usize::MAX);
    let page_size = usize::try_from(params.page_size).unwrap_or(usize::MAX);
    let items = shelves.into_iter().skip(offset).take(page_size).collect();
    Ok(offset_list_page_data(items, total, params))
}

/// Place or replace one shelf and its whole member set.
pub async fn upsert_featured_shelf<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    operator_id: u64,
    command: UpsertFeaturedShelfCommand,
) -> ApiResult<SdkWorkResourceData<FeaturedShelfAdminRecord>> {
    Ok(item_data(
        service
            .upsert_featured_shelf(tenant_id, operator_id, &command)
            .await?,
    ))
}

/// Remove one shelf and its members. A missing shelf is not an error.
pub async fn delete_featured_shelf<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    scope: &str,
    shelf_code: &str,
) -> ApiResult<()> {
    service
        .delete_featured_shelf(tenant_id, scope, shelf_code)
        .await?;
    Ok(())
}

pub async fn list_categories<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    category_type: &str,
    visible_only: bool,
    status: Option<i16>,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<SkillCategoryRecord>> {
    query.validate()?;
    let params = query.offset_params()?;
    let (items, total) = service
        .list_categories_page(
            tenant_id,
            category_type,
            params,
            query.search_keyword(),
            visible_only,
            status,
        )
        .await?;
    Ok(offset_list_page_data(items, total, params))
}

pub async fn get_category<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    category_id: u64,
) -> ApiResult<SdkWorkResourceData<SkillCategoryRecord>> {
    Ok(item_data(
        service.get_category(tenant_id, category_id).await?,
    ))
}

pub async fn create_category<R: SkillsRepository>(
    service: &SkillsService<R>,
    record: SkillCategoryRecord,
) -> ApiResult<SdkWorkResourceData<SkillCategoryRecord>> {
    Ok(item_data(service.create_category(record).await?))
}

pub async fn update_category<R: SkillsRepository>(
    service: &SkillsService<R>,
    record: SkillCategoryRecord,
) -> ApiResult<SdkWorkResourceData<SkillCategoryRecord>> {
    Ok(item_data(service.update_category(record).await?))
}

pub async fn delete_category<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    category_id: u64,
) -> ApiResult<SdkWorkCommandData> {
    service.delete_category(tenant_id, category_id).await?;
    Ok(SdkWorkCommandData::accepted())
}

pub async fn move_category<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    category_id: u64,
    direction: crate::commands::SkillCategoryMoveDirection,
) -> ApiResult<SdkWorkCommandData> {
    let direction = match direction {
        crate::commands::SkillCategoryMoveDirection::Up => {
            sdkwork_intelligence_skills_service::SkillCategoryMoveDirection::Up
        }
        crate::commands::SkillCategoryMoveDirection::Down => {
            sdkwork_intelligence_skills_service::SkillCategoryMoveDirection::Down
        }
    };
    service
        .move_category(tenant_id, category_id, direction)
        .await?;
    Ok(SdkWorkCommandData::accepted())
}

pub async fn list_capabilities<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<SkillCapabilityRecord>> {
    query.validate()?;
    let params = query.offset_params()?;
    let (items, total) = service
        .list_capabilities_page(tenant_id, params, query.search_keyword())
        .await?;
    Ok(offset_list_page_data(items, total, params))
}

pub async fn get_capability<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    capability_id: u64,
) -> ApiResult<SdkWorkResourceData<SkillCapabilityRecord>> {
    Ok(item_data(
        service.get_capability(tenant_id, capability_id).await?,
    ))
}

pub async fn create_capability<R: SkillsRepository>(
    service: &SkillsService<R>,
    record: SkillCapabilityRecord,
) -> ApiResult<SdkWorkResourceData<SkillCapabilityRecord>> {
    Ok(item_data(service.create_capability(record).await?))
}

pub async fn update_capability<R: SkillsRepository>(
    service: &SkillsService<R>,
    record: SkillCapabilityRecord,
) -> ApiResult<SdkWorkResourceData<SkillCapabilityRecord>> {
    Ok(item_data(service.update_capability(record).await?))
}

pub async fn list_artifacts<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    package_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<SkillArtifactRecord>> {
    query.validate()?;
    let params = query.offset_params()?;
    let (items, total) = service
        .list_artifacts_page(tenant_id, package_id, params)
        .await?;
    Ok(offset_list_page_data(items, total, params))
}

pub async fn list_installable_artifacts<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    package_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<SkillArtifactRecord>> {
    query.validate()?;
    let params = query.offset_params()?;
    let (items, total) = service
        .list_installable_artifacts_page(tenant_id, organization_id, user_id, package_id, params)
        .await?;
    Ok(offset_list_page_data(items, total, params))
}

pub async fn create_artifact<R: SkillsRepository>(
    service: &SkillsService<R>,
    artifact: SkillArtifactRecord,
) -> ApiResult<SdkWorkResourceData<SkillArtifactRecord>> {
    Ok(item_data(service.create_artifact(artifact).await?))
}

pub async fn install_skill<R: SkillsRepository>(
    service: &SkillsService<R>,
    record: SkillInstallationRecord,
) -> ApiResult<SdkWorkResourceData<SkillInstallationRecord>> {
    Ok(item_data(service.install_skill(record).await?))
}

pub async fn update_installation<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    subject_kind: &str,
    subject_id: u64,
    mut record: SkillInstallationRecord,
) -> ApiResult<SdkWorkResourceData<SkillInstallationRecord>> {
    let current = service
        .get_installation(
            tenant_id,
            organization_id,
            subject_kind,
            subject_id,
            record.id,
        )
        .await?;
    if current.version != record.version {
        let unchanged = current.install_status == record.install_status
            && current.enabled == record.enabled
            && current.artifact_id == record.artifact_id
            && current.config == record.config;
        if unchanged {
            return Ok(item_data(current));
        }
        return Err(ApiProblem::conflict(
            "skill installation version changed; reload before retrying",
        ));
    }
    record.tenant_id = current.tenant_id;
    record.organization_id = current.organization_id;
    record.subject_kind = current.subject_kind;
    record.subject_id = current.subject_id;
    record.package_id = current.package_id;
    record.installed_by_user_id = current.installed_by_user_id;
    record.installed_at = current.installed_at;
    Ok(item_data(service.update_installation(record).await?))
}

pub async fn list_installations<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    subject_kind: &str,
    subject_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<SkillInstallationRecord>> {
    query.validate()?;
    let params = query.offset_params()?;
    let (items, total) = service
        .list_installations_page(tenant_id, organization_id, subject_kind, subject_id, params)
        .await?;
    Ok(offset_list_page_data(items, total, params))
}

/// Reads the tenant's role-restriction policy for the Skill catalog.
pub async fn get_visibility_policy<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
) -> ApiResult<SdkWorkResourceData<VisibilityPolicyRecord>> {
    Ok(item_data(service.get_visibility_policy(tenant_id).await?))
}

/// Flips the tenant's role-restriction policy with optimistic concurrency.
pub async fn update_visibility_policy<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    command: &UpdateVisibilityPolicyCommand,
    updated_by: u64,
) -> ApiResult<SdkWorkResourceData<VisibilityPolicyRecord>> {
    let record = service
        .update_visibility_policy(
            tenant_id,
            command.role_restriction_enabled,
            command.expected_version,
            updated_by,
        )
        .await?;
    visibility_policy_cache().invalidate("skills", tenant_id);
    Ok(item_data(record))
}
