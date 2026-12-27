use sdkwork_featured_contract::FeaturedShelfRecord;
use sdkwork_intelligence_skills_service::{
    FeaturedShelfAdminRecord, SkillsRepository, SkillsService, SkillsServiceError,
    UpsertFeaturedShelfCommand,
};
use sdkwork_skills_contract::{
    PublicMarketPublicationRecord, SkillArtifactRecord, SkillCapabilityRecord,
    SkillCategoryRecord, SkillInstallationRecord, SkillLifecycleStatus, SkillPackageRecord,
    SkillPackageSummary, SkillRecord, VisibilityPolicyRecord,
};
use sdkwork_utils_rust::data_visibility::{VisibilityFilter, VisibilityPolicy, VisibilityViewer};
use sdkwork_utils_rust::{
    offset_list_page_data, SdkWorkCommandData, SdkWorkPageData, SdkWorkResourceData,
};

use crate::commands::UpdateVisibilityPolicyCommand;
use crate::list_query::SdkWorkListQuery;
use crate::response::{item_data, ApiProblem, ApiResult};

impl From<SkillsServiceError> for ApiProblem {
    fn from(error: SkillsServiceError) -> Self {
        match error {
            SkillsServiceError::NotFound(message) => ApiProblem::not_found(message),
            SkillsServiceError::InvalidArgument(message) => ApiProblem::bad_request(message),
            SkillsServiceError::Conflict(message) => ApiProblem::conflict(message),
            SkillsServiceError::OrganizationScopeRequired(message) => {
                ApiProblem::organization_access_denied(message)
            }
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
    organization_id: u64,
    viewer_role_codes: &[String],
) -> ApiResult<VisibilityFilter> {
    // The database is the single authority. Reading the policy on every
    // consumer request keeps an enable/disable write immediately effective
    // across instances; a process-local cache would leave a stale-open window.
    let record = service
        .get_visibility_policy(tenant_id, organization_id)
        .await?;
    let policy = VisibilityPolicy {
        role_restriction_enabled: record.role_restriction_enabled,
        version: record.version,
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
    let visibility =
        catalog_visibility(service, tenant_id, organization_id, viewer_role_codes).await?;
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

/// Public-market listing for the backend-admin import picker
/// (`marketplace.public.list`): the shared tenant-global and platform-global
/// tiers only. Like [`list_hub_skills_admin`] this is a management view, so
/// it ignores the tenant role-restriction policy; the declarations in
/// `specs/organization-global-fallback.json` bound the read to the verified
/// tenant's public tiers.
pub async fn list_public_skills<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    user_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<SkillRecord>> {
    query.validate()?;
    let params = query.offset_params()?;
    let filter = query.catalog_filter();
    let visibility =
        VisibilityFilter::new(&VisibilityPolicy::all_roles(), VisibilityViewer::default());
    let (items, total) = service
        .list_public_skills_page(
            tenant_id,
            user_id,
            params,
            query.search_keyword(),
            &filter,
            &visibility,
        )
        .await?;
    Ok(offset_list_page_data(items, total, params))
}

/// Clones one public-market package into the caller's organization
/// (`marketplace.public.import`); a `TENANT` login is rejected by the
/// service with the organization-scope problem (`40304`).
pub async fn import_public_skill_package<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    package_id: u64,
) -> ApiResult<SdkWorkResourceData<SkillPackageRecord>> {
    Ok(item_data(
        service
            .import_public_skill_package(tenant_id, organization_id, operator_id, package_id)
            .await?,
    ))
}

/// Publishes one organization-owned package into the verified tenant's shared
/// public-market bucket (`marketplace.public.publish`); a `TENANT` login is
/// rejected by the service with the organization-scope problem (`40304`).
pub async fn publish_public_skill_package<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    package_id: u64,
) -> ApiResult<SdkWorkResourceData<PublicMarketPublicationRecord>> {
    Ok(item_data(
        service
            .publish_public_skill_package(tenant_id, organization_id, operator_id, package_id)
            .await?,
    ))
}

/// Withdraws one organization package's public-market clone
/// (`marketplace.public.unpublish`); a `TENANT` login is rejected with `40304`.
pub async fn unpublish_public_skill_package<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    package_id: u64,
) -> ApiResult<SdkWorkCommandData> {
    service
        .unpublish_public_skill_package(tenant_id, organization_id, package_id)
        .await?;
    Ok(SdkWorkCommandData::accepted())
}

/// Lists the caller organization's active public-market publications
/// (`marketplace.public.publications`) in the standard offset page envelope.
/// The repository read returns the exact organization scope, and the shared
/// list query supplies the page window and total.
pub async fn list_public_skill_publications<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<PublicMarketPublicationRecord>> {
    query.validate()?;
    let params = query.offset_params()?;
    let records = service
        .list_public_skill_publications(tenant_id, organization_id)
        .await?;
    let total = i64::try_from(records.len()).unwrap_or(i64::MAX);
    let offset = usize::try_from(params.offset).unwrap_or(usize::MAX);
    let page_size = usize::try_from(params.page_size).unwrap_or(usize::MAX);
    let items = records.into_iter().skip(offset).take(page_size).collect();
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
    let visibility =
        catalog_visibility(service, tenant_id, organization_id, viewer_role_codes).await?;
    Ok(item_data(
        service
            .get_skill(tenant_id, organization_id, user_id, skill_key, &visibility)
            .await?,
    ))
}

pub async fn list_skill_packages<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<SkillPackageRecord>> {
    query.validate()?;
    let lifecycle_status = query.lifecycle_status_filter()?;
    let params = query.offset_params()?;
    let filter = query.catalog_filter();
    let (items, total) = service
        .list_skill_packages_page(
            tenant_id,
            organization_id,
            params,
            query.search_keyword(),
            &filter,
            lifecycle_status,
        )
        .await?;
    Ok(offset_list_page_data(items, total, params))
}

/// Tenant-and-organization scoped package counts under the list's catalog
/// filters. No pagination is validated or forwarded: the aggregate always
/// covers every matching row, so its `total` equals the list total for the
/// same filters.
pub async fn summarize_skill_packages<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    query: &crate::SkillPackageSummaryQuery,
) -> ApiResult<SkillPackageSummary> {
    let lifecycle_status = query.lifecycle_status_filter()?;
    let filter = query.catalog_filter();
    Ok(service
        .summarize_skill_packages(
            tenant_id,
            organization_id,
            query.search_keyword(),
            &filter,
            lifecycle_status,
        )
        .await?)
}

pub async fn list_owned_skill_packages<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    owner_user_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<SkillPackageRecord>> {
    query.validate()?;
    let params = query.offset_params()?;
    let (items, total) = service
        .list_owned_skill_packages_page(
            tenant_id,
            organization_id,
            owner_user_id,
            params,
            query.search_keyword(),
        )
        .await?;
    Ok(offset_list_page_data(items, total, params))
}

pub async fn get_skill_package<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    package_id: u64,
) -> ApiResult<SdkWorkResourceData<SkillPackageRecord>> {
    Ok(item_data(
        service
            .get_skill_package(tenant_id, organization_id, package_id)
            .await?,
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
    let visibility =
        catalog_visibility(service, tenant_id, organization_id, viewer_role_codes).await?;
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
    let visibility =
        catalog_visibility(service, tenant_id, organization_id, viewer_role_codes).await?;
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
    let visibility =
        catalog_visibility(service, tenant_id, organization_id, viewer_role_codes).await?;
    service
        .get_marketplace_skill_package(tenant_id, organization_id, user_id, package_id, &visibility)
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
    organization_id: u64,
    package_id: u64,
) -> ApiResult<()> {
    service
        .delete_skill_package(tenant_id, organization_id, package_id)
        .await?;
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
    let source_status = target_status
        .bulk_source_status()
        .ok_or_else(|| ApiProblem::bad_request("target status must be active or disabled"))?;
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
    organization_id: u64,
    target_status: SkillLifecycleStatus,
) -> ApiResult<BulkSetStatusResult> {
    let updated_count = service
        .set_skill_packages_status(tenant_id, organization_id, target_status)
        .await?;
    bulk_package_result(target_status, updated_count)
}

/// Tenant-wide bulk category enable/disable, scoped to the caller's tenant
/// and (when named) one category type. Status values are the stored codes:
/// `1` enables, `0` disables.
pub async fn set_skill_categories_status<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    category_type: Option<&str>,
    target_status: i16,
) -> ApiResult<BulkSetStatusResult> {
    let updated_count = service
        .set_skill_categories_status(tenant_id, organization_id, category_type, target_status)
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

/// Whether a curated shelf and its governance columns are visible to one
/// consumer.
///
/// The shelf audience lane is independent of its role grants: `public` and
/// `tenant` are tenant-wide, `organization` belongs to the caller's
/// organization, and `private` belongs to its creator. Grants only narrow the
/// shelf further when the tenant policy is on.
fn featured_shelf_visible_to_viewer(
    record: &FeaturedShelfAdminRecord,
    organization_id: u64,
    user_id: u64,
    visibility: &VisibilityFilter,
) -> bool {
    let lane_visible = match record.visibility.as_str() {
        "public" | "tenant" => true,
        "organization" => record.organization_id == organization_id,
        "private" => record.created_by == user_id,
        _ => false,
    };
    let role_restricted = record
        .allowed_role_codes
        .iter()
        .any(|code| !code.trim().is_empty());
    lane_visible && visibility.allows_record(role_restricted, &record.allowed_role_codes)
}

/// Curated shelves of one catalog scope for the authenticated consumer.
///
/// A shelf is a single placement or a collection, and its members are package
/// keys this catalog resolves. The shelf's own audience/role grants and every
/// member's catalogue visibility are both applied before the page and totals
/// are computed; shelves whose members are all hidden disappear instead of
/// leaking their title or keys.
pub async fn list_featured_shelves<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    scope: &str,
    query: &SdkWorkListQuery,
    viewer_role_codes: &[String],
) -> ApiResult<SdkWorkPageData<FeaturedShelfRecord>> {
    query.validate()?;
    let params = query.offset_params()?;
    let visibility =
        catalog_visibility(service, tenant_id, organization_id, viewer_role_codes).await?;
    let records = service
        .list_featured_shelves_admin(tenant_id, organization_id, scope)
        .await?;
    let keyword = query.search_keyword().map(str::to_lowercase);
    let mut shelves = Vec::new();
    for record in records {
        if !featured_shelf_visible_to_viewer(&record, organization_id, user_id, &visibility) {
            continue;
        }
        let mut shelf = record.shelf;
        let shelf_items = std::mem::take(&mut shelf.items);
        let mut items = Vec::with_capacity(shelf_items.len());
        for item in shelf_items {
            if service
                .catalog_skill_package_visible(
                    tenant_id,
                    organization_id,
                    user_id,
                    item.item_key.as_str(),
                    &visibility,
                )
                .await?
            {
                items.push(item);
            }
        }
        if items.is_empty() {
            continue;
        }
        shelf.items = items;
        if let Some(keyword) = keyword.as_deref() {
            let matches = shelf.title.to_lowercase().contains(keyword)
                || shelf.shelf_code.to_lowercase().contains(keyword)
                || shelf
                    .description
                    .as_deref()
                    .is_some_and(|description| description.to_lowercase().contains(keyword));
            if !matches {
                continue;
            }
        }
        shelves.push(shelf);
    }
    let total = i64::try_from(shelves.len()).unwrap_or(i64::MAX);
    let offset = usize::try_from(params.offset).unwrap_or(usize::MAX);
    let page_size = usize::try_from(params.page_size).unwrap_or(usize::MAX);
    let items = shelves.into_iter().skip(offset).take(page_size).collect();
    Ok(offset_list_page_data(items, total, params))
}

/// Curated shelves plus the governance columns the Admin surface edits.
///
/// The curated list is small, so the catalog filters and pages it in memory after
/// one store read. The page info still reports the honest total, which is what
/// the Admin table renders.
pub async fn list_featured_shelves_admin<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    scope: &str,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<FeaturedShelfAdminRecord>> {
    query.validate()?;
    let params = query.offset_params()?;
    let mut shelves = service
        .list_featured_shelves_admin(tenant_id, organization_id, scope)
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

/// Public-market featured shelves for the admin import picker (tenant-global
/// tier of the verified tenant), same keyword/pagination shape as the
/// organization shelf listing.
pub async fn list_public_featured_shelves<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    scope: &str,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<FeaturedShelfAdminRecord>> {
    query.validate()?;
    let params = query.offset_params()?;
    let mut shelves = service
        .list_public_featured_shelves(tenant_id, scope)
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

/// Clone one public-market featured shelf into the caller's organization.
pub async fn import_public_featured_shelf<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    scope: &str,
    shelf_code: &str,
) -> ApiResult<SdkWorkResourceData<FeaturedShelfAdminRecord>> {
    Ok(item_data(
        service
            .import_public_featured_shelf(
                tenant_id,
                organization_id,
                operator_id,
                scope,
                shelf_code,
            )
            .await?,
    ))
}

/// Place or replace one shelf and its whole member set.
pub async fn upsert_featured_shelf<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    command: UpsertFeaturedShelfCommand,
) -> ApiResult<SdkWorkResourceData<FeaturedShelfAdminRecord>> {
    Ok(item_data(
        service
            .upsert_featured_shelf(tenant_id, organization_id, operator_id, &command)
            .await?,
    ))
}

/// Remove one shelf and its members. A missing shelf is not an error.
pub async fn delete_featured_shelf<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    scope: &str,
    shelf_code: &str,
) -> ApiResult<()> {
    service
        .delete_featured_shelf(tenant_id, organization_id, scope, shelf_code)
        .await?;
    Ok(())
}

pub async fn list_categories<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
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
            organization_id,
            category_type,
            params,
            query.search_keyword(),
            visible_only,
            status,
        )
        .await?;
    Ok(offset_list_page_data(items, total, params))
}

/// Public-market skill categories for the admin import picker.
pub async fn list_public_categories<R: SkillsRepository>(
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
        .list_public_categories_page(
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

/// Clone one public-market skill category (with its ancestor chain) into the
/// caller's organization.
pub async fn import_public_category<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    category_id: u64,
) -> ApiResult<SdkWorkResourceData<SkillCategoryRecord>> {
    Ok(item_data(
        service
            .import_public_category(tenant_id, organization_id, category_id)
            .await?,
    ))
}

pub async fn get_category<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    category_id: u64,
) -> ApiResult<SdkWorkResourceData<SkillCategoryRecord>> {
    Ok(item_data(
        service
            .get_category(tenant_id, organization_id, category_id)
            .await?,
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
    organization_id: u64,
    category_id: u64,
) -> ApiResult<SdkWorkCommandData> {
    service
        .delete_category(tenant_id, organization_id, category_id)
        .await?;
    Ok(SdkWorkCommandData::accepted())
}

pub async fn move_category<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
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
        .move_category(tenant_id, organization_id, category_id, direction)
        .await?;
    Ok(SdkWorkCommandData::accepted())
}

pub async fn list_capabilities<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<SkillCapabilityRecord>> {
    query.validate()?;
    let params = query.offset_params()?;
    let (items, total) = service
        .list_capabilities_page(tenant_id, organization_id, params, query.search_keyword())
        .await?;
    Ok(offset_list_page_data(items, total, params))
}

pub async fn get_capability<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    capability_id: u64,
) -> ApiResult<SdkWorkResourceData<SkillCapabilityRecord>> {
    Ok(item_data(
        service
            .get_capability(tenant_id, organization_id, capability_id)
            .await?,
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
    organization_id: u64,
    package_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<SkillArtifactRecord>> {
    query.validate()?;
    let params = query.offset_params()?;
    let (items, total) = service
        .list_artifacts_page(tenant_id, organization_id, package_id, params)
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
    tenant_id: u64,
    organization_id: u64,
    artifact: SkillArtifactRecord,
) -> ApiResult<SdkWorkResourceData<SkillArtifactRecord>> {
    Ok(item_data(
        service
            .create_artifact(tenant_id, organization_id, artifact)
            .await?,
    ))
}

pub async fn update_skill_artifact<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    artifact: SkillArtifactRecord,
) -> ApiResult<SdkWorkResourceData<SkillArtifactRecord>> {
    Ok(item_data(
        service
            .update_artifact(tenant_id, organization_id, artifact)
            .await?,
    ))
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
    organization_id: u64,
) -> ApiResult<SdkWorkResourceData<VisibilityPolicyRecord>> {
    Ok(item_data(
        service
            .get_visibility_policy(tenant_id, organization_id)
            .await?,
    ))
}

/// Flips the tenant's role-restriction policy with optimistic concurrency.
pub async fn update_visibility_policy<R: SkillsRepository>(
    service: &SkillsService<R>,
    tenant_id: u64,
    organization_id: u64,
    command: &UpdateVisibilityPolicyCommand,
    updated_by: u64,
) -> ApiResult<SdkWorkResourceData<VisibilityPolicyRecord>> {
    let record = service
        .update_visibility_policy(
            tenant_id,
            organization_id,
            command.role_restriction_enabled,
            command.expected_version,
            updated_by,
        )
        .await?;
    Ok(item_data(record))
}

#[cfg(test)]
mod tests {
    use sdkwork_intelligence_skills_service::{
        FeaturedShelfMemberCommand, InMemorySkillsRepository, UpsertFeaturedShelfCommand,
    };
    use sdkwork_skills_contract::SkillVisibility;
    use sdkwork_utils_rust::CatalogViewQuery;

    use super::*;

    const TENANT: u64 = 100_001;
    const OPERATOR: u64 = 7;

    fn member(item_key: &str, sort_order: i32) -> FeaturedShelfMemberCommand {
        FeaturedShelfMemberCommand {
            item_key: item_key.to_string(),
            sort_order,
            install_with_collection: true,
            display_name: None,
            display_description: None,
        }
    }

    fn shelf(
        code: &str,
        sort_order: i32,
        visibility: &str,
        roles: &[&str],
        members: &[&str],
    ) -> UpsertFeaturedShelfCommand {
        UpsertFeaturedShelfCommand {
            scope: "skill".to_string(),
            shelf_code: code.to_string(),
            kind: "collection".to_string(),
            title: code.to_string(),
            description: None,
            title_locales: serde_json::json!({}),
            description_locales: serde_json::json!({}),
            artwork_url: None,
            sort_order,
            visibility: Some(visibility.to_string()),
            allowed_role_codes: roles.iter().map(|role| (*role).to_string()).collect(),
            members: members
                .iter()
                .enumerate()
                .map(|(index, key)| member(key, i32::try_from(index).unwrap_or(0) * 10))
                .collect(),
        }
    }

    async fn seeded_service() -> SkillsService<InMemorySkillsRepository> {
        let repository = InMemorySkillsRepository::new();
        repository.seed_catalog_package(TENANT, "open", SkillVisibility::Public, 0, 0, &[]);
        repository.seed_catalog_package(
            TENANT,
            "restricted",
            SkillVisibility::Public,
            0,
            0,
            &["org_finance".to_string()],
        );
        repository.seed_catalog_package(
            TENANT,
            "org-member",
            SkillVisibility::Organization,
            42,
            0,
            &[],
        );
        let service = SkillsService::new(repository);
        seed_shelves(&service, 0).await;
        service
    }

    async fn seed_shelves(service: &SkillsService<InMemorySkillsRepository>, organization_id: u64) {
        for command in [
            shelf("mixed", 10, "public", &[], &["open", "restricted"]),
            shelf("finance-granted", 20, "public", &["org_finance"], &["open"]),
            shelf("restricted-only", 30, "public", &[], &["restricted"]),
            shelf("org-gated", 40, "organization", &[], &["open"]),
            shelf("private-gated", 50, "private", &[], &["open"]),
            shelf("org-member", 60, "public", &[], &["org-member"]),
        ] {
            service
                .upsert_featured_shelf(TENANT, organization_id, OPERATOR, &command)
                .await
                .expect("seed curated shelf");
        }
    }

    async fn enable_policy(service: &SkillsService<InMemorySkillsRepository>) {
        let command = UpdateVisibilityPolicyCommand {
            role_restriction_enabled: true,
            expected_version: 1,
        };
        let record = update_visibility_policy(service, TENANT, 0, &command, OPERATOR)
            .await
            .expect("enable skills role restriction");
        assert!(record.item.role_restriction_enabled);
    }

    async fn list(
        service: &SkillsService<InMemorySkillsRepository>,
        organization_id: u64,
        user_id: u64,
        roles: &[&str],
        query: &SdkWorkListQuery,
    ) -> SdkWorkPageData<FeaturedShelfRecord> {
        let roles: Vec<String> = roles.iter().map(|role| (*role).to_string()).collect();
        list_featured_shelves(
            service,
            TENANT,
            organization_id,
            user_id,
            "skill",
            query,
            &roles,
        )
        .await
        .expect("list visible featured shelves")
    }

    fn codes(page: &SdkWorkPageData<FeaturedShelfRecord>) -> Vec<&str> {
        page.items
            .iter()
            .map(|shelf| shelf.shelf_code.as_str())
            .collect()
    }

    fn keys(shelf: &FeaturedShelfRecord) -> Vec<&str> {
        shelf
            .items
            .iter()
            .map(|item| item.item_key.as_str())
            .collect()
    }

    #[tokio::test]
    async fn policy_toggle_is_immediately_effective_without_a_cache() {
        let service = seeded_service().await;
        let query = SdkWorkListQuery::default();
        let before = list(&service, 0, 0, &[], &query).await;
        assert_eq!(
            codes(&before),
            ["mixed", "finance-granted", "restricted-only", "org-gated"]
        );
        assert_eq!(keys(&before.items[0]), ["open", "restricted"]);

        enable_policy(&service).await;
        let enabled = list(&service, 0, 0, &[], &query).await;
        assert_eq!(codes(&enabled), ["mixed", "org-gated"]);
        assert_eq!(keys(&enabled.items[0]), ["open"]);

        let disabled = update_visibility_policy(
            &service,
            TENANT,
            0,
            &UpdateVisibilityPolicyCommand {
                role_restriction_enabled: false,
                expected_version: 1,
            },
            OPERATOR,
        )
        .await
        .expect("disable skills role restriction");
        assert!(!disabled.item.role_restriction_enabled);
        let after = list(&service, 0, 0, &[], &query).await;
        assert_eq!(codes(&after), codes(&before));
    }

    #[tokio::test]
    async fn enabled_policy_filters_by_server_roles_and_member_visibility() {
        let service = seeded_service().await;
        enable_policy(&service).await;
        let query = SdkWorkListQuery::default();

        let no_roles = list(&service, 0, 0, &[], &query).await;
        assert_eq!(codes(&no_roles), ["mixed", "org-gated"]);
        assert_eq!(no_roles.page_info.total_items.as_deref(), Some("2"));

        let finance = list(&service, 0, 0, &["org_finance"], &query).await;
        assert_eq!(
            codes(&finance),
            ["mixed", "finance-granted", "restricted-only", "org-gated"]
        );
        assert_eq!(keys(&finance.items[0]), ["open", "restricted"]);
        assert_eq!(finance.page_info.total_items.as_deref(), Some("4"));

        let other_role = list(&service, 0, 0, &["org_auditor"], &query).await;
        assert_eq!(codes(&other_role), ["mixed", "org-gated"]);

        // Changing only the IAM viewer roles takes effect on the next read.
        let changed = list(&service, 0, 0, &["org_finance"], &query).await;
        assert_eq!(changed.page_info.total_items.as_deref(), Some("4"));
    }

    #[tokio::test]
    async fn shelf_and_member_audience_lanes_are_checked_independently() {
        let service = seeded_service().await;
        seed_shelves(&service, 42).await;
        enable_policy(&service).await;
        let query = SdkWorkListQuery::default();

        // Member package is restricted to organization 42; the shelf is public.
        let tenant_scope = list(&service, 0, 0, &[], &query).await;
        assert!(!codes(&tenant_scope).contains(&"org-member"));
        assert!(!codes(&tenant_scope).contains(&"private-gated"));
        let org_scope = list(&service, 42, 0, &["org_finance"], &query).await;
        assert!(codes(&org_scope).contains(&"org-member"));
        assert!(codes(&org_scope).contains(&"org-gated"));
        assert!(!codes(&org_scope).contains(&"private-gated"));
        let org_members = org_scope
            .items
            .iter()
            .find(|shelf| shelf.shelf_code == "org-member")
            .expect("organization member shelf");
        assert_eq!(keys(org_members), ["org-member"]);

        // `organization` and `private` shelf lanes follow the stored audience
        // columns (`organization_id` / `created_by`) inside the exact scope.
        let in_org = list(&service, 0, 0, &[], &query).await;
        assert!(codes(&in_org).contains(&"org-gated"));
        let owner = list(&service, 0, OPERATOR, &[], &query).await;
        assert!(codes(&owner).contains(&"private-gated"));
        assert!(!codes(&in_org).contains(&"private-gated"));
        let org_owner = list(&service, 42, OPERATOR, &[], &query).await;
        assert!(codes(&org_owner).contains(&"private-gated"));
    }

    #[tokio::test]
    async fn forged_query_role_codes_never_widens_the_filter() {
        let service = seeded_service().await;
        enable_policy(&service).await;
        let forged = SdkWorkListQuery {
            catalog: CatalogViewQuery {
                category_code: None,
                role_codes: Some("org_finance".to_string()),
            },
            ..SdkWorkListQuery::default()
        };
        let page = list(&service, 0, 0, &[], &forged).await;
        assert_eq!(codes(&page), ["mixed", "org-gated"]);
        assert_eq!(keys(&page.items[0]), ["open"]);
    }

    #[tokio::test]
    async fn pagination_and_totals_come_from_the_filtered_shelves() {
        let service = seeded_service().await;
        enable_policy(&service).await;
        let page = |number: i32| SdkWorkListQuery {
            page: Some(number),
            page_size: Some(2),
            ..SdkWorkListQuery::default()
        };
        let first = list(&service, 0, 0, &["org_finance"], &page(1)).await;
        assert_eq!(codes(&first), ["mixed", "finance-granted"]);
        assert_eq!(first.page_info.total_items.as_deref(), Some("4"));
        assert_eq!(first.page_info.total_pages, Some(2));
        assert_eq!(first.page_info.has_more, Some(true));
        let second = list(&service, 0, 0, &["org_finance"], &page(2)).await;
        assert_eq!(codes(&second), ["restricted-only", "org-gated"]);
        assert_eq!(second.page_info.total_items.as_deref(), Some("4"));
        assert_eq!(second.page_info.has_more, Some(false));
    }

    #[tokio::test]
    async fn admin_projection_stays_complete_after_policy_is_enabled() {
        let service = seeded_service().await;
        enable_policy(&service).await;
        let admin =
            list_featured_shelves_admin(&service, TENANT, 0, "skill", &SdkWorkListQuery::default())
                .await
                .expect("admin featured shelves");
        assert_eq!(admin.items.len(), 6);
        assert_eq!(
            admin
                .items
                .iter()
                .map(|record| record.shelf.shelf_code.as_str())
                .collect::<Vec<_>>(),
            [
                "mixed",
                "finance-granted",
                "restricted-only",
                "org-gated",
                "private-gated",
                "org-member"
            ]
        );
        let mixed = admin
            .items
            .iter()
            .find(|record| record.shelf.shelf_code == "mixed")
            .expect("admin sees the mixed shelf");
        assert_eq!(mixed.shelf.items.len(), 2);
    }
}
