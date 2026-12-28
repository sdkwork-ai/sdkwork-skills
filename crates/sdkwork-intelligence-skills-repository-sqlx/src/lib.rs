mod catalog_snapshot;
mod json_util;
mod postgres;
mod support;

pub use catalog_snapshot::{
    snapshot_window_rows_from_env, SkillCatalogLoader, SkillCatalogSnapshot,
};
pub use postgres::{refresh_catalog_card, try_refresh_catalog_card};

#[cfg(test)]
mod json_util_tests;
#[cfg(test)]
mod postgres_tests;

use async_trait::async_trait;
use std::sync::Arc;

use sdkwork_database_id::SnowflakeIdGenerator;
use sdkwork_featured_contract::FeaturedShelfRecord;
use sdkwork_intelligence_skills_service::{
    FeaturedShelfAdminRecord, SkillsRepository, SkillsResult, UpsertFeaturedShelfCommand,
};
use sdkwork_skills_contract::{
    PublicMarketPublicationRecord, SkillArtifactRecord, SkillCapabilityRecord, SkillCategoryRecord,
    SkillInstallationRecord, SkillPackageRecord, SkillPackageSummary, SkillRecord,
    VisibilityPolicyRecord,
};
use sdkwork_utils_rust::data_visibility::VisibilityFilter;
use sdkwork_utils_rust::{CatalogViewFilter, OffsetListPageParams};
use sdkwork_web_bootstrap::CatalogCache;
use sqlx::PgPool;

#[derive(Clone)]
pub struct SqlxSkillsRepository {
    pool: PgPool,
    id_generator: SnowflakeIdGenerator,
    /// Process catalog snapshot. `None` keeps every page on the statement,
    /// which is the right shape for a caller that never wires a refresher.
    catalog_cache: Option<Arc<CatalogCache<SkillCatalogSnapshot>>>,
}

impl SqlxSkillsRepository {
    pub fn new(pool: PgPool, id_generator: SnowflakeIdGenerator) -> Self {
        Self {
            pool,
            id_generator,
            catalog_cache: None,
        }
    }

    /// Attach the process catalog snapshot so an unfiltered marketplace page is
    /// answered from memory instead of the read-model statement.
    pub fn with_catalog_cache(mut self, cache: Arc<CatalogCache<SkillCatalogSnapshot>>) -> Self {
        self.catalog_cache = Some(cache);
        self
    }

    /// Best-effort invalidation after a committed catalog write.
    ///
    /// The flag only asks the refresher to rebuild soon; the refresh task owns
    /// every failure, so a write never fails because of it.
    fn invalidate_catalog(&self) {
        if let Some(cache) = &self.catalog_cache {
            cache.mark_dirty();
        }
    }
}

#[async_trait]
impl SkillsRepository for SqlxSkillsRepository {
    async fn list_skill_packages_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        params: OffsetListPageParams,
        keyword: Option<&str>,
        filter: &CatalogViewFilter,
        lifecycle_status: Option<sdkwork_skills_contract::SkillLifecycleStatus>,
    ) -> SkillsResult<(Vec<SkillPackageRecord>, i64)> {
        postgres::list_skill_packages_page(
            &self.pool,
            tenant_id,
            organization_id,
            params,
            keyword,
            filter,
            lifecycle_status,
        )
        .await
    }

    async fn summarize_skill_packages(
        &self,
        tenant_id: u64,
        organization_id: u64,
        keyword: Option<&str>,
        filter: &CatalogViewFilter,
        lifecycle_status: Option<sdkwork_skills_contract::SkillLifecycleStatus>,
    ) -> SkillsResult<SkillPackageSummary> {
        postgres::summarize_skill_packages(
            &self.pool,
            tenant_id,
            organization_id,
            keyword,
            filter,
            lifecycle_status,
        )
        .await
    }

    async fn list_featured_shelves(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> SkillsResult<Vec<FeaturedShelfRecord>> {
        postgres::list_featured_shelves(&self.pool, tenant_id, organization_id, scope).await
    }

    async fn list_featured_shelves_admin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> SkillsResult<Vec<FeaturedShelfAdminRecord>> {
        postgres::list_featured_shelves_admin(&self.pool, tenant_id, organization_id, scope).await
    }

    async fn list_public_featured_shelves(
        &self,
        tenant_id: u64,
        scope: &str,
    ) -> SkillsResult<Vec<FeaturedShelfAdminRecord>> {
        postgres::list_public_featured_shelves(&self.pool, tenant_id, scope).await
    }

    async fn get_public_featured_shelf(
        &self,
        tenant_id: u64,
        scope: &str,
        shelf_code: &str,
    ) -> SkillsResult<FeaturedShelfAdminRecord> {
        postgres::get_public_featured_shelf(&self.pool, tenant_id, scope, shelf_code).await
    }

    async fn upsert_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        command: &UpsertFeaturedShelfCommand,
    ) -> SkillsResult<FeaturedShelfAdminRecord> {
        postgres::upsert_featured_shelf(
            &self.pool,
            &self.id_generator,
            tenant_id,
            organization_id,
            operator_id,
            command,
        )
        .await
    }

    async fn delete_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
        shelf_code: &str,
    ) -> SkillsResult<()> {
        postgres::delete_featured_shelf(&self.pool, tenant_id, organization_id, scope, shelf_code)
            .await
    }

    async fn list_owned_skill_packages_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        owner_user_id: u64,
        params: OffsetListPageParams,
        keyword: Option<&str>,
    ) -> SkillsResult<(Vec<SkillPackageRecord>, i64)> {
        postgres::list_owned_skill_packages_page(
            &self.pool,
            tenant_id,
            organization_id,
            owner_user_id,
            params,
            keyword,
        )
        .await
    }

    async fn get_skill_package(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_id: u64,
    ) -> SkillsResult<SkillPackageRecord> {
        postgres::get_skill_package(&self.pool, tenant_id, organization_id, package_id).await
    }

    async fn list_marketplace_skill_packages_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        params: OffsetListPageParams,
        keyword: Option<&str>,
        filter: &CatalogViewFilter,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<(Vec<SkillPackageRecord>, i64)> {
        postgres::list_marketplace_skill_packages_page(
            &self.pool,
            tenant_id,
            organization_id,
            user_id,
            params,
            keyword,
            filter,
            visibility,
        )
        .await
    }

    async fn get_marketplace_skill_package(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        package_id: u64,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<SkillPackageRecord> {
        postgres::get_marketplace_skill_package(
            &self.pool,
            tenant_id,
            organization_id,
            user_id,
            package_id,
            visibility,
        )
        .await
    }

    async fn catalog_skill_package_visible(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        package_key: &str,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<bool> {
        postgres::catalog_skill_package_visible(
            &self.pool,
            tenant_id,
            organization_id,
            user_id,
            package_key,
            visibility,
        )
        .await
    }

    async fn create_skill_package(
        &self,
        package: SkillPackageRecord,
        initial_artifact: SkillArtifactRecord,
    ) -> SkillsResult<SkillPackageRecord> {
        let record = postgres::create_skill_package(
            &self.pool,
            &self.id_generator,
            package,
            initial_artifact,
        )
        .await?;
        self.invalidate_catalog();
        Ok(record)
    }

    async fn update_skill_package(
        &self,
        package: SkillPackageRecord,
    ) -> SkillsResult<SkillPackageRecord> {
        let record =
            postgres::update_skill_package(&self.pool, &self.id_generator, package).await?;
        self.invalidate_catalog();
        Ok(record)
    }

    async fn delete_skill_package(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_id: u64,
    ) -> SkillsResult<()> {
        let result =
            postgres::delete_skill_package(&self.pool, tenant_id, organization_id, package_id)
                .await?;
        self.invalidate_catalog();
        Ok(result)
    }

    async fn has_published_artifact(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_id: u64,
    ) -> SkillsResult<bool> {
        postgres::has_published_artifact(&self.pool, tenant_id, organization_id, package_id).await
    }

    async fn set_skill_packages_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        source_status: sdkwork_skills_contract::SkillLifecycleStatus,
        target_status: sdkwork_skills_contract::SkillLifecycleStatus,
    ) -> SkillsResult<u64> {
        let moved = postgres::set_skill_packages_status(
            &self.pool,
            tenant_id,
            organization_id,
            source_status,
            target_status,
        )
        .await?;
        self.invalidate_catalog();
        Ok(moved)
    }

    async fn list_skills_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        params: OffsetListPageParams,
        keyword: Option<&str>,
        filter: &CatalogViewFilter,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<(Vec<SkillRecord>, i64)> {
        postgres::list_skills_page(
            &self.pool,
            self.catalog_cache.as_deref(),
            tenant_id,
            organization_id,
            user_id,
            params,
            keyword,
            filter,
            visibility,
        )
        .await
    }

    async fn get_skill(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        skill_key: &str,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<SkillRecord> {
        postgres::get_skill(
            &self.pool,
            tenant_id,
            organization_id,
            user_id,
            skill_key,
            visibility,
        )
        .await
    }

    async fn list_public_skills_page(
        &self,
        tenant_id: u64,
        user_id: u64,
        params: OffsetListPageParams,
        keyword: Option<&str>,
        filter: &CatalogViewFilter,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<(Vec<SkillRecord>, i64)> {
        postgres::list_public_skills_page(
            &self.pool, tenant_id, user_id, params, keyword, filter, visibility,
        )
        .await
    }

    async fn get_public_skill_package(
        &self,
        tenant_id: u64,
        package_id: u64,
    ) -> SkillsResult<SkillPackageRecord> {
        postgres::get_public_skill_package(&self.pool, tenant_id, package_id).await
    }

    async fn import_public_skill_package(
        &self,
        package: SkillPackageRecord,
        source_tenant_id: u64,
        source_package_id: u64,
    ) -> SkillsResult<SkillPackageRecord> {
        let record = postgres::import_public_skill_package(
            &self.pool,
            &self.id_generator,
            package,
            source_tenant_id,
            source_package_id,
        )
        .await?;
        self.invalidate_catalog();
        Ok(record)
    }

    async fn publish_public_skill_package(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        package_id: u64,
    ) -> SkillsResult<PublicMarketPublicationRecord> {
        let record = postgres::publish_public_skill_package(
            &self.pool,
            &self.id_generator,
            tenant_id,
            organization_id,
            operator_id,
            package_id,
        )
        .await?;
        self.invalidate_catalog();
        Ok(record)
    }

    async fn unpublish_public_skill_package(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_id: u64,
    ) -> SkillsResult<()> {
        postgres::unpublish_public_skill_package(
            &self.pool,
            tenant_id,
            organization_id,
            package_id,
        )
        .await?;
        self.invalidate_catalog();
        Ok(())
    }

    async fn list_public_skill_publications(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> SkillsResult<Vec<PublicMarketPublicationRecord>> {
        postgres::list_public_skill_publications(&self.pool, tenant_id, organization_id).await
    }

    async fn get_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> SkillsResult<VisibilityPolicyRecord> {
        postgres::get_visibility_policy(&self.pool, tenant_id, organization_id).await
    }

    async fn update_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
        role_restriction_enabled: bool,
        expected_version: u64,
        updated_by: u64,
    ) -> SkillsResult<VisibilityPolicyRecord> {
        postgres::update_visibility_policy(
            &self.pool,
            tenant_id,
            organization_id,
            role_restriction_enabled,
            expected_version,
            updated_by,
        )
        .await
    }

    async fn get_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_id: u64,
    ) -> SkillsResult<SkillCategoryRecord> {
        postgres::get_category(&self.pool, tenant_id, organization_id, category_id).await
    }

    async fn list_categories_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_type: &str,
        params: OffsetListPageParams,
        keyword: Option<&str>,
        visible_only: bool,
        status: Option<i16>,
    ) -> SkillsResult<(Vec<SkillCategoryRecord>, i64)> {
        postgres::list_categories_page(
            &self.pool,
            tenant_id,
            organization_id,
            category_type,
            params,
            keyword,
            visible_only,
            status,
        )
        .await
    }

    async fn list_public_categories_page(
        &self,
        tenant_id: u64,
        category_type: &str,
        params: OffsetListPageParams,
        keyword: Option<&str>,
        visible_only: bool,
        status: Option<i16>,
    ) -> SkillsResult<(Vec<SkillCategoryRecord>, i64)> {
        postgres::list_public_categories_page(
            &self.pool,
            tenant_id,
            category_type,
            params,
            keyword,
            visible_only,
            status,
        )
        .await
    }

    async fn get_public_category(
        &self,
        tenant_id: u64,
        category_id: u64,
    ) -> SkillsResult<SkillCategoryRecord> {
        postgres::get_public_category(&self.pool, tenant_id, category_id).await
    }

    async fn get_organization_skill_package_by_key(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_key: &str,
    ) -> SkillsResult<Option<SkillPackageRecord>> {
        postgres::get_organization_skill_package_by_key(
            &self.pool,
            tenant_id,
            organization_id,
            package_key,
        )
        .await
    }

    async fn get_public_skill_package_by_key(
        &self,
        tenant_id: u64,
        package_key: &str,
    ) -> SkillsResult<SkillPackageRecord> {
        postgres::get_public_skill_package_by_key(&self.pool, tenant_id, package_key).await
    }

    async fn set_skill_categories_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_type: Option<&str>,
        source_status: i16,
        target_status: i16,
    ) -> SkillsResult<u64> {
        let moved = postgres::set_skill_categories_status(
            &self.pool,
            tenant_id,
            organization_id,
            category_type,
            source_status,
            target_status,
        )
        .await?;
        self.invalidate_catalog();
        Ok(moved)
    }

    async fn upsert_category(
        &self,
        record: SkillCategoryRecord,
    ) -> SkillsResult<SkillCategoryRecord> {
        let record = postgres::upsert_category(&self.pool, &self.id_generator, record).await?;
        self.invalidate_catalog();
        Ok(record)
    }

    async fn delete_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_id: u64,
    ) -> SkillsResult<SkillCategoryRecord> {
        let record =
            postgres::delete_category(&self.pool, tenant_id, organization_id, category_id).await?;
        self.invalidate_catalog();
        Ok(record)
    }

    async fn apply_category_order(
        &self,
        tenant_id: u64,
        organization_id: u64,
        orders: &[(u64, i32)],
    ) -> SkillsResult<()> {
        let result =
            postgres::apply_category_order(&self.pool, tenant_id, organization_id, orders).await?;
        self.invalidate_catalog();
        Ok(result)
    }

    async fn count_skills_in_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_id: u64,
    ) -> SkillsResult<i64> {
        postgres::count_skills_in_category(&self.pool, tenant_id, organization_id, category_id)
            .await
    }

    async fn list_capabilities_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        params: OffsetListPageParams,
        keyword: Option<&str>,
    ) -> SkillsResult<(Vec<SkillCapabilityRecord>, i64)> {
        postgres::list_capabilities_page(&self.pool, tenant_id, organization_id, params, keyword)
            .await
    }

    async fn get_capability(
        &self,
        tenant_id: u64,
        organization_id: u64,
        capability_id: u64,
    ) -> SkillsResult<SkillCapabilityRecord> {
        postgres::get_capability(&self.pool, tenant_id, organization_id, capability_id).await
    }

    async fn upsert_capability(
        &self,
        record: SkillCapabilityRecord,
    ) -> SkillsResult<SkillCapabilityRecord> {
        postgres::upsert_capability(&self.pool, &self.id_generator, record).await
    }

    async fn list_artifacts_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_id: u64,
        params: OffsetListPageParams,
    ) -> SkillsResult<(Vec<SkillArtifactRecord>, i64)> {
        postgres::list_artifacts_page(&self.pool, tenant_id, organization_id, package_id, params)
            .await
    }

    async fn get_artifact(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_id: u64,
        artifact_id: u64,
    ) -> SkillsResult<SkillArtifactRecord> {
        postgres::get_scoped_artifact(
            &self.pool,
            tenant_id,
            organization_id,
            package_id,
            artifact_id,
        )
        .await
    }

    async fn list_installable_artifacts_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        package_id: u64,
        params: OffsetListPageParams,
    ) -> SkillsResult<(Vec<SkillArtifactRecord>, i64)> {
        postgres::list_installable_artifacts_page(
            &self.pool,
            tenant_id,
            organization_id,
            user_id,
            package_id,
            params,
        )
        .await
    }

    async fn create_artifact(
        &self,
        tenant_id: u64,
        organization_id: u64,
        artifact: SkillArtifactRecord,
    ) -> SkillsResult<SkillArtifactRecord> {
        postgres::create_artifact(
            &self.pool,
            &self.id_generator,
            tenant_id,
            organization_id,
            artifact,
        )
        .await
    }

    async fn update_artifact(
        &self,
        tenant_id: u64,
        organization_id: u64,
        artifact: SkillArtifactRecord,
    ) -> SkillsResult<SkillArtifactRecord> {
        postgres::update_artifact(
            &self.pool,
            &self.id_generator,
            tenant_id,
            organization_id,
            artifact,
        )
        .await
    }

    async fn install_skill(
        &self,
        record: SkillInstallationRecord,
    ) -> SkillsResult<SkillInstallationRecord> {
        let record = postgres::install_skill(&self.pool, &self.id_generator, record).await?;
        self.invalidate_catalog();
        Ok(record)
    }

    async fn get_installation(
        &self,
        tenant_id: u64,
        organization_id: u64,
        subject_kind: &str,
        subject_id: u64,
        installation_id: u64,
    ) -> SkillsResult<SkillInstallationRecord> {
        postgres::get_scoped_installation(
            &self.pool,
            tenant_id,
            organization_id,
            subject_kind,
            subject_id,
            installation_id,
        )
        .await
    }

    async fn update_installation(
        &self,
        record: SkillInstallationRecord,
    ) -> SkillsResult<SkillInstallationRecord> {
        postgres::update_installation(&self.pool, record).await
    }

    async fn list_installations_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        subject_kind: &str,
        subject_id: u64,
        params: OffsetListPageParams,
    ) -> SkillsResult<(Vec<SkillInstallationRecord>, i64)> {
        postgres::list_installations_page(
            &self.pool,
            tenant_id,
            organization_id,
            subject_kind,
            subject_id,
            params,
        )
        .await
    }
}
