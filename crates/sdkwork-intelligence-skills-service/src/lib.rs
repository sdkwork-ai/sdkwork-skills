mod featured;
mod in_memory;
mod validation;

#[cfg(test)]
mod featured_tests;
#[cfg(test)]
mod public_market_tests;
#[cfg(test)]
mod validation_tests;

use async_trait::async_trait;
use sdkwork_featured_contract::FeaturedShelfRecord;
use sdkwork_skills_contract::{
    SkillArtifactRecord, SkillArtifactStatus, SkillCapabilityRecord, SkillCategoryRecord,
    SkillInstallationRecord, SkillInstallationStatus, SkillLifecycleStatus, SkillPackageRecord,
    SkillPackageSummary, SkillRecord, SkillVisibility, VisibilityPolicyRecord,
};
use sdkwork_utils_rust::data_visibility::VisibilityFilter;
use sdkwork_utils_rust::{CatalogViewFilter, OffsetListPageParams};
use thiserror::Error;

pub use featured::{
    validate_featured_shelf_command, FeaturedShelfAdminRecord, FeaturedShelfMemberCommand,
    UpsertFeaturedShelfCommand, FEATURED_KINDS, FEATURED_SCOPES,
};
pub use in_memory::InMemorySkillsRepository;

#[derive(Debug, Error)]
pub enum SkillsServiceError {
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("conflict: {0}")]
    Conflict(String),
    /// The operation is bound to one non-zero organization, so a `TENANT`
    /// login (sentinel organization `0`) cannot perform it; the caller must
    /// sign in with an `ORGANIZATION` login instead (`40304`).
    #[error("organization scope required: {0}")]
    OrganizationScopeRequired(String),
    #[error("repository error: {0}")]
    Repository(String),
}

pub type SkillsResult<T> = Result<T, SkillsServiceError>;

#[async_trait]
pub trait SkillsRepository: Send + Sync {
    async fn list_skill_packages_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        params: OffsetListPageParams,
        keyword: Option<&str>,
        filter: &CatalogViewFilter,
        lifecycle_status: Option<SkillLifecycleStatus>,
    ) -> SkillsResult<(Vec<SkillPackageRecord>, i64)>;
    /// Aggregate every package in the resolved tenant+organization scope under
    /// the same catalog filters as [`Self::list_skill_packages_page`], without
    /// a pagination window.
    async fn summarize_skill_packages(
        &self,
        tenant_id: u64,
        organization_id: u64,
        keyword: Option<&str>,
        filter: &CatalogViewFilter,
        lifecycle_status: Option<SkillLifecycleStatus>,
    ) -> SkillsResult<SkillPackageSummary>;
    async fn list_owned_skill_packages_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        owner_user_id: u64,
        params: OffsetListPageParams,
        keyword: Option<&str>,
    ) -> SkillsResult<(Vec<SkillPackageRecord>, i64)>;
    async fn get_skill_package(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_id: u64,
    ) -> SkillsResult<SkillPackageRecord>;
    async fn list_marketplace_skill_packages_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        params: OffsetListPageParams,
        keyword: Option<&str>,
        filter: &CatalogViewFilter,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<(Vec<SkillPackageRecord>, i64)>;
    async fn get_marketplace_skill_package(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        package_id: u64,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<SkillPackageRecord>;
    /// True when a `package_key` resolves to an active marketplace package for
    /// this viewer: same catalogue audience and role predicate as
    /// [`Self::get_marketplace_skill_package`], without projecting the row.
    ///
    /// Featured-shelf members are package keys, so the consumer path resolves
    /// each key through this gate instead of trusting the curation row.
    async fn catalog_skill_package_visible(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        package_key: &str,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<bool>;
    async fn create_skill_package(
        &self,
        package: SkillPackageRecord,
        initial_artifact: SkillArtifactRecord,
    ) -> SkillsResult<SkillPackageRecord>;
    async fn update_skill_package(
        &self,
        package: SkillPackageRecord,
    ) -> SkillsResult<SkillPackageRecord>;
    async fn delete_skill_package(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_id: u64,
    ) -> SkillsResult<()>;

    /// True when the package owns a published artifact. Enabling a package
    /// (`disabled`/`draft`/`archived -> active`) requires one, mirroring the
    /// create rule, so a bulk enable can never publish an uninstallable row.
    async fn has_published_artifact(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_id: u64,
    ) -> SkillsResult<bool>;

    /// Tenant-wide bulk package status flip in one transaction: every live
    /// package at `source_status` moves to `target_status` together with its
    /// definition projection and one catalog revision bump. Returns the
    /// number of rows moved.
    async fn set_skill_packages_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        source_status: SkillLifecycleStatus,
        target_status: SkillLifecycleStatus,
    ) -> SkillsResult<u64>;

    async fn list_skills_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        params: OffsetListPageParams,
        keyword: Option<&str>,
        filter: &CatalogViewFilter,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<(Vec<SkillRecord>, i64)>;
    async fn get_skill(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        skill_key: &str,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<SkillRecord>;

    /// Public-market catalog page: only the tenant-global tier
    /// (`tenant_id` = verified tenant, `organization_id = 0`) and the
    /// platform-global tier (`tenant_id = 0`, `organization_id = 0`) rows,
    /// under the same published/approved and visibility predicates as
    /// [`Self::list_skills_page`]. This is the declared base-data fallback
    /// read of `API_SPEC.md` section 10.4.2; every returned record carries
    /// its `tenant_id`/`organization_id` so the tiers stay distinguishable,
    /// and the caller's own organization rows are never included.
    async fn list_public_skills_page(
        &self,
        tenant_id: u64,
        user_id: u64,
        params: OffsetListPageParams,
        keyword: Option<&str>,
        filter: &CatalogViewFilter,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<(Vec<SkillRecord>, i64)>;

    /// One package from the public tiers (see [`Self::list_public_skills_page`])
    /// by id, or `NotFound` when the id is not a public package of the
    /// verified tenant.
    async fn get_public_skill_package(
        &self,
        tenant_id: u64,
        package_id: u64,
    ) -> SkillsResult<SkillPackageRecord>;

    /// Clones the public package identified by `source_tenant_id` +
    /// `source_package_id` into the organization scope carried by `package`
    /// (`tenant_id`/`organization_id` on the record), copying every
    /// non-yanked artifact row and its capability bindings verbatim inside
    /// one transaction. Returns the created organization package.
    async fn import_public_skill_package(
        &self,
        package: SkillPackageRecord,
        source_tenant_id: u64,
        source_package_id: u64,
    ) -> SkillsResult<SkillPackageRecord>;

    /// The tenant's role-restriction policy for this catalog.
    async fn get_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> SkillsResult<VisibilityPolicyRecord>;
    /// Updates the policy with optimistic concurrency (`expected_version = 0`
    /// creates the first row).
    async fn update_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
        role_restriction_enabled: bool,
        expected_version: u64,
        updated_by: u64,
    ) -> SkillsResult<VisibilityPolicyRecord>;

    async fn get_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_id: u64,
    ) -> SkillsResult<SkillCategoryRecord>;
    /// Raw curated shelves of one scope, in curation order, each with its
    /// members. This store projection does not apply viewer visibility; the
    /// consumer read in `sdkwork-routes-skills-common` applies the shelf and
    /// member audience/role gates.
    ///
    /// Curation is its own model: a shelf is a single placement or a collection,
    /// and its members are package keys this catalog resolves. A deployment with
    /// no curation rows answers an empty list.
    async fn list_featured_shelves(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> SkillsResult<Vec<FeaturedShelfRecord>>;

    /// Curated shelves of one scope with the visibility and role columns Admin
    /// edits. Consumer surfaces must apply their viewer gates before returning
    /// curation to callers.
    async fn list_featured_shelves_admin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> SkillsResult<Vec<FeaturedShelfAdminRecord>>;

    /// Place or replace one shelf together with its whole member set.
    ///
    /// Replacing the set keeps curation editing idempotent: the request carries
    /// the members the shelf should end up with, and a member dropped from the
    /// list is dropped from the shelf.
    async fn upsert_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        command: &UpsertFeaturedShelfCommand,
    ) -> SkillsResult<FeaturedShelfAdminRecord>;

    /// Remove one shelf and its members. A missing shelf is not an error.
    async fn delete_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
        shelf_code: &str,
    ) -> SkillsResult<()>;

    async fn list_categories_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_type: &str,
        params: OffsetListPageParams,
        keyword: Option<&str>,
        visible_only: bool,
        status: Option<i16>,
    ) -> SkillsResult<(Vec<SkillCategoryRecord>, i64)>;

    /// Paged public-market skill categories: only the shared tenant-global
    /// (`organization_id = 0`) tier of the verified tenant plus the
    /// platform-global (`tenant_id = 0, organization_id = 0`) tier, readable
    /// under either login scope. Every returned record carries its
    /// `tenant_id`/`organization_id`, keeping the tiers distinguishable.
    async fn list_public_categories_page(
        &self,
        tenant_id: u64,
        category_type: &str,
        params: OffsetListPageParams,
        keyword: Option<&str>,
        visible_only: bool,
        status: Option<i16>,
    ) -> SkillsResult<(Vec<SkillCategoryRecord>, i64)>;

    /// One public-market category by id from the shared tiers above.
    async fn get_public_category(
        &self,
        tenant_id: u64,
        category_id: u64,
    ) -> SkillsResult<SkillCategoryRecord>;

    /// Public-market featured shelves of one scope from the tenant-global
    /// tier (`organization_id = 0`) of the verified tenant.
    async fn list_public_featured_shelves(
        &self,
        tenant_id: u64,
        scope: &str,
    ) -> SkillsResult<Vec<FeaturedShelfAdminRecord>>;

    /// One public-market featured shelf by its stable shelf code.
    async fn get_public_featured_shelf(
        &self,
        tenant_id: u64,
        scope: &str,
        shelf_code: &str,
    ) -> SkillsResult<FeaturedShelfAdminRecord>;

    /// The caller organization's own package for one package key, when it
    /// owns one (any non-deleted row). Used while importing a public featured
    /// shelf so members resolve against the organization's inventory.
    async fn get_organization_skill_package_by_key(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_key: &str,
    ) -> SkillsResult<Option<SkillPackageRecord>>;

    /// One public-market package by its `package_key` (shared tiers, active
    /// only), used to clone shelf members into the target organization.
    async fn get_public_skill_package_by_key(
        &self,
        tenant_id: u64,
        package_key: &str,
    ) -> SkillsResult<SkillPackageRecord>;

    /// Tenant-wide bulk category status flip in one statement, scoped to the
    /// caller's own tenant rows and one category type. Returns rows moved.
    async fn set_skill_categories_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_type: Option<&str>,
        source_status: i16,
        target_status: i16,
    ) -> SkillsResult<u64>;
    async fn upsert_category(
        &self,
        record: SkillCategoryRecord,
    ) -> SkillsResult<SkillCategoryRecord>;
    async fn delete_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_id: u64,
    ) -> SkillsResult<SkillCategoryRecord>;
    /// Rewrites one sibling group's order from the caller-computed set.
    async fn apply_category_order(
        &self,
        tenant_id: u64,
        organization_id: u64,
        orders: &[(u64, i32)],
    ) -> SkillsResult<()>;
    /// Number of live skills filed under one category.
    async fn count_skills_in_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_id: u64,
    ) -> SkillsResult<i64>;

    async fn list_capabilities_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        params: OffsetListPageParams,
        keyword: Option<&str>,
    ) -> SkillsResult<(Vec<SkillCapabilityRecord>, i64)>;
    async fn get_capability(
        &self,
        tenant_id: u64,
        organization_id: u64,
        capability_id: u64,
    ) -> SkillsResult<SkillCapabilityRecord>;
    async fn upsert_capability(
        &self,
        record: SkillCapabilityRecord,
    ) -> SkillsResult<SkillCapabilityRecord>;

    async fn list_artifacts_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_id: u64,
        params: OffsetListPageParams,
    ) -> SkillsResult<(Vec<SkillArtifactRecord>, i64)>;
    /// One artifact of a package, addressed by its id.
    async fn get_artifact(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_id: u64,
        artifact_id: u64,
    ) -> SkillsResult<SkillArtifactRecord>;
    async fn list_installable_artifacts_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        package_id: u64,
        params: OffsetListPageParams,
    ) -> SkillsResult<(Vec<SkillArtifactRecord>, i64)>;
    async fn create_artifact(
        &self,
        tenant_id: u64,
        organization_id: u64,
        artifact: SkillArtifactRecord,
    ) -> SkillsResult<SkillArtifactRecord>;

    async fn install_skill(
        &self,
        record: SkillInstallationRecord,
    ) -> SkillsResult<SkillInstallationRecord>;
    async fn get_installation(
        &self,
        tenant_id: u64,
        organization_id: u64,
        subject_kind: &str,
        subject_id: u64,
        installation_id: u64,
    ) -> SkillsResult<SkillInstallationRecord>;
    async fn update_installation(
        &self,
        record: SkillInstallationRecord,
    ) -> SkillsResult<SkillInstallationRecord>;
    async fn list_installations_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        subject_kind: &str,
        subject_id: u64,
        params: OffsetListPageParams,
    ) -> SkillsResult<(Vec<SkillInstallationRecord>, i64)>;
}

/// Which sibling a category move swaps the category with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillCategoryMoveDirection {
    Up,
    Down,
}

#[derive(Clone)]
pub struct SkillsService<R: SkillsRepository> {
    repository: R,
}

impl<R: SkillsRepository> SkillsService<R> {
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    pub async fn list_hub_skills_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        params: OffsetListPageParams,
        keyword: Option<&str>,
        filter: &CatalogViewFilter,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<(Vec<SkillRecord>, i64)> {
        self.repository
            .list_skills_page(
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

    pub async fn get_skill(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        skill_key: &str,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<SkillRecord> {
        validation::validate_skill_key(skill_key)?;
        self.repository
            .get_skill(tenant_id, organization_id, user_id, skill_key, visibility)
            .await
    }

    /// Public-market catalog page for the admin import picker. The verified
    /// tenant bounds the tenant-global tier; the caller's organization is
    /// deliberately not a parameter of the read, because the public market
    /// is by definition the shared `organization_id = 0` bucket (plus the
    /// platform-global tier), readable under either login scope.
    pub async fn list_public_skills_page(
        &self,
        tenant_id: u64,
        user_id: u64,
        params: OffsetListPageParams,
        keyword: Option<&str>,
        filter: &CatalogViewFilter,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<(Vec<SkillRecord>, i64)> {
        self.repository
            .list_public_skills_page(tenant_id, user_id, params, keyword, filter, visibility)
            .await
    }

    /// Imports one public-market package into the caller's organization by
    /// cloning it under the resolved `(tenant_id, organization_id)` scope.
    ///
    /// The target organization is the import destination, and a `TENANT`
    /// login has no non-zero organization to own the clone, so it is
    /// rejected with `OrganizationScopeRequired` instead of silently
    /// cloning into the tenant-global bucket. Only an active public package
    /// can be imported; the clone starts organization-visible, unfeatured,
    /// and owned by the importing operator, while its artifacts (including
    /// capability bindings) are copied verbatim by the repository
    /// transaction. A package whose `skill_key`, `package_key`, or `code`
    /// already exists in the target organization conflicts instead of
    /// overwriting the existing row.
    pub async fn import_public_skill_package(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        package_id: u64,
    ) -> SkillsResult<SkillPackageRecord> {
        if organization_id == 0 {
            return Err(SkillsServiceError::OrganizationScopeRequired(
                "importing a public skill package requires an ORGANIZATION login".to_string(),
            ));
        }
        let source = self
            .repository
            .get_public_skill_package(tenant_id, package_id)
            .await?;
        if source.status != SkillLifecycleStatus::Active {
            return Err(SkillsServiceError::InvalidArgument(
                "only an active public skill package can be imported".to_string(),
            ));
        }
        let clone = SkillPackageRecord {
            id: 0,
            uuid: String::new(),
            tenant_id,
            organization_id,
            owner_user_id: operator_id,
            skill_key: source.skill_key,
            package_key: source.package_key,
            code: source.code,
            display_name: source.display_name,
            summary: source.summary,
            description: source.description,
            categories: source.categories,
            tags: source.tags,
            allowed_role_codes: source.allowed_role_codes,
            cover_ref: source.cover_ref,
            screenshot_refs: source.screenshot_refs,
            status: SkillLifecycleStatus::Active,
            visibility: SkillVisibility::Organization,
            featured: false,
            sort_weight: 0,
            version: 0,
            created_at: String::new(),
            updated_at: String::new(),
            deleted_at: None,
        };
        validation::validate_skill_package_record(&clone)?;
        self.repository
            .import_public_skill_package(clone, source.tenant_id, source.id)
            .await
    }

    pub async fn list_skill_packages_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        params: OffsetListPageParams,
        keyword: Option<&str>,
        filter: &CatalogViewFilter,
        lifecycle_status: Option<SkillLifecycleStatus>,
    ) -> SkillsResult<(Vec<SkillPackageRecord>, i64)> {
        self.repository
            .list_skill_packages_page(
                tenant_id,
                organization_id,
                params,
                keyword,
                filter,
                lifecycle_status,
            )
            .await
    }

    pub async fn summarize_skill_packages(
        &self,
        tenant_id: u64,
        organization_id: u64,
        keyword: Option<&str>,
        filter: &CatalogViewFilter,
        lifecycle_status: Option<SkillLifecycleStatus>,
    ) -> SkillsResult<SkillPackageSummary> {
        self.repository
            .summarize_skill_packages(
                tenant_id,
                organization_id,
                keyword,
                filter,
                lifecycle_status,
            )
            .await
    }

    pub async fn list_owned_skill_packages_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        owner_user_id: u64,
        params: OffsetListPageParams,
        keyword: Option<&str>,
    ) -> SkillsResult<(Vec<SkillPackageRecord>, i64)> {
        self.repository
            .list_owned_skill_packages_page(
                tenant_id,
                organization_id,
                owner_user_id,
                params,
                keyword,
            )
            .await
    }

    pub async fn get_skill_package(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_id: u64,
    ) -> SkillsResult<SkillPackageRecord> {
        self.repository
            .get_skill_package(tenant_id, organization_id, package_id)
            .await
    }

    /// Curated shelves of one scope.
    ///
    /// The scope is validated here because it selects a catalog: an unknown scope
    /// is a caller mistake, not an empty shelf.
    pub async fn list_featured_shelves(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> SkillsResult<Vec<FeaturedShelfRecord>> {
        const SCOPES: [&str; 4] = ["plugin", "skill", "mcp", "expert"];
        if !SCOPES.contains(&scope) {
            return Err(SkillsServiceError::InvalidArgument(format!(
                "unsupported featured scope: {scope}"
            )));
        }
        self.repository
            .list_featured_shelves(tenant_id, organization_id, scope)
            .await
    }

    pub async fn list_marketplace_skill_packages_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        params: OffsetListPageParams,
        keyword: Option<&str>,
        filter: &CatalogViewFilter,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<(Vec<SkillPackageRecord>, i64)> {
        self.repository
            .list_marketplace_skill_packages_page(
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

    pub async fn get_marketplace_skill_package(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        package_id: u64,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<SkillPackageRecord> {
        self.repository
            .get_marketplace_skill_package(
                tenant_id,
                organization_id,
                user_id,
                package_id,
                visibility,
            )
            .await
    }

    pub async fn catalog_skill_package_visible(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        package_key: &str,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<bool> {
        self.repository
            .catalog_skill_package_visible(
                tenant_id,
                organization_id,
                user_id,
                package_key,
                visibility,
            )
            .await
    }

    pub async fn get_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> SkillsResult<VisibilityPolicyRecord> {
        self.repository
            .get_visibility_policy(tenant_id, organization_id)
            .await
    }

    pub async fn update_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
        role_restriction_enabled: bool,
        expected_version: u64,
        updated_by: u64,
    ) -> SkillsResult<VisibilityPolicyRecord> {
        self.repository
            .update_visibility_policy(
                tenant_id,
                organization_id,
                role_restriction_enabled,
                expected_version,
                updated_by,
            )
            .await
    }

    pub async fn create_skill_package(
        &self,
        package: SkillPackageRecord,
        initial_artifact: SkillArtifactRecord,
    ) -> SkillsResult<SkillPackageRecord> {
        validation::validate_skill_package_record(&package)?;
        validation::validate_artifact_record(&initial_artifact)?;
        if package.id != 0 {
            return Err(SkillsServiceError::InvalidArgument(
                "new skill package id must be zero".to_string(),
            ));
        }
        if initial_artifact.id != 0 || initial_artifact.package_id != 0 {
            return Err(SkillsServiceError::InvalidArgument(
                "new initial artifact id and package_id must be zero".to_string(),
            ));
        }
        if package.tenant_id != initial_artifact.tenant_id {
            return Err(SkillsServiceError::InvalidArgument(
                "package and initial artifact tenant_id must match".to_string(),
            ));
        }
        if package.status == SkillLifecycleStatus::Active
            && initial_artifact.status != SkillArtifactStatus::Published
        {
            return Err(SkillsServiceError::InvalidArgument(
                "an active package requires a published initial artifact".to_string(),
            ));
        }
        self.repository
            .create_skill_package(package, initial_artifact)
            .await
    }

    pub async fn update_skill_package(
        &self,
        package: SkillPackageRecord,
    ) -> SkillsResult<SkillPackageRecord> {
        validation::validate_skill_package_record(&package)?;
        if package.id == 0 || package.version == 0 {
            return Err(SkillsServiceError::InvalidArgument(
                "existing skill package id and version are required".to_string(),
            ));
        }
        // Enabling a package mirrors the create rule: it must own a published
        // artifact, or the marketplace would list a row nobody can install.
        if package.status == SkillLifecycleStatus::Active {
            let current = self
                .repository
                .get_skill_package(package.tenant_id, package.organization_id, package.id)
                .await?;
            if current.status != SkillLifecycleStatus::Active
                && !self
                    .repository
                    .has_published_artifact(package.tenant_id, package.organization_id, package.id)
                    .await?
            {
                return Err(SkillsServiceError::InvalidArgument(
                    "an active package requires a published artifact".to_string(),
                ));
            }
        }
        self.repository.update_skill_package(package).await
    }

    pub async fn delete_skill_package(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_id: u64,
    ) -> SkillsResult<()> {
        self.repository
            .delete_skill_package(tenant_id, organization_id, package_id)
            .await
    }

    /// Tenant-wide bulk enable/disable. Only the `active`/`disabled` pair is
    /// accepted, and enabling requires every moved package to own a published
    /// artifact (the same rule as a single enable), checked in the store
    /// transaction so a bulk flip never publishes an uninstallable row.
    pub async fn set_skill_packages_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        target_status: SkillLifecycleStatus,
    ) -> SkillsResult<u64> {
        let source_status = target_status.bulk_source_status().ok_or_else(|| {
            SkillsServiceError::InvalidArgument(
                "target status must be active or disabled".to_string(),
            )
        })?;
        self.repository
            .set_skill_packages_status(tenant_id, organization_id, source_status, target_status)
            .await
    }

    pub async fn get_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_id: u64,
    ) -> SkillsResult<SkillCategoryRecord> {
        self.repository
            .get_category(tenant_id, organization_id, category_id)
            .await
    }

    pub async fn list_categories_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_type: &str,
        params: OffsetListPageParams,
        keyword: Option<&str>,
        visible_only: bool,
        status: Option<i16>,
    ) -> SkillsResult<(Vec<SkillCategoryRecord>, i64)> {
        self.repository
            .list_categories_page(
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

    /// Public-market skill category page for the admin import picker. Like the
    /// skill catalog public read this is a management view (hidden/inactive
    /// rows stay visible for the picker) over the shared tiers only.
    pub async fn list_public_categories_page(
        &self,
        tenant_id: u64,
        category_type: &str,
        params: OffsetListPageParams,
        keyword: Option<&str>,
        visible_only: bool,
        status: Option<i16>,
    ) -> SkillsResult<(Vec<SkillCategoryRecord>, i64)> {
        self.repository
            .list_public_categories_page(
                tenant_id,
                category_type,
                params,
                keyword,
                visible_only,
                status,
            )
            .await
    }

    /// Imports one public-market category into the caller's organization,
    /// preserving its ancestor chain: every public ancestor not already owned
    /// by the organization is cloned top-down first, then the selected
    /// category itself; `parent_id` is remapped to the newly created parent.
    /// A category code that already exists in the target organization
    /// conflicts (`Conflict`) instead of overwriting the organization row.
    pub async fn import_public_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_id: u64,
    ) -> SkillsResult<SkillCategoryRecord> {
        if organization_id == 0 {
            return Err(SkillsServiceError::OrganizationScopeRequired(
                "importing a public skill category requires an ORGANIZATION login".to_string(),
            ));
        }
        let mut chain: Vec<SkillCategoryRecord> = Vec::new();
        let mut current = self
            .repository
            .get_public_category(tenant_id, category_id)
            .await?;
        let mut visited: Vec<u64> = vec![current.id];
        loop {
            let parent_id = match current.parent_id {
                Some(parent_id) => parent_id,
                None => break,
            };
            if visited.contains(&parent_id) || chain.len() >= 16 {
                return Err(SkillsServiceError::InvalidArgument(
                    "public category ancestor chain is cyclic or too deep".to_string(),
                ));
            }
            let parent = self
                .repository
                .get_public_category(tenant_id, parent_id)
                .await?;
            visited.push(parent_id);
            current = parent;
            chain.push(current.clone());
        }
        chain.reverse();
        chain.push(
            self.repository
                .get_public_category(tenant_id, category_id)
                .await?,
        );
        let mut mapped_parent: Option<u64> = None;
        let mut created: Option<SkillCategoryRecord> = None;
        for source in chain {
            let mut clone = SkillCategoryRecord {
                id: 0,
                uuid: String::new(),
                tenant_id,
                organization_id,
                category_type: source.category_type.clone(),
                code: source.code,
                name: source.name,
                description: source.description,
                parent_id: mapped_parent,
                sort_weight: source.sort_weight,
                icon_ref: source.icon_ref,
                tags: validation::normalize_category_tags(&source.tags),
                attributes: validation::normalize_category_attributes(source.attributes),
                permission_code: source.permission_code,
                visible: source.visible,
                status: source.status,
                version: 0,
                created_at: String::new(),
                updated_at: String::new(),
            };
            validation::validate_category_record(&clone)?;
            clone.tags = validation::normalize_category_tags(&clone.tags);
            clone.attributes = validation::normalize_category_attributes(clone.attributes);
            let stored = self.repository.upsert_category(clone).await?;
            mapped_parent = Some(stored.id);
            created = Some(stored);
        }
        created.ok_or_else(|| {
            SkillsServiceError::NotFound(format!("public skill category {category_id}"))
        })
    }

    /// Public-market featured shelves of one scope (tenant-global tier).
    pub async fn list_public_featured_shelves(
        &self,
        tenant_id: u64,
        scope: &str,
    ) -> SkillsResult<Vec<FeaturedShelfAdminRecord>> {
        if !FEATURED_SCOPES.contains(&scope) {
            return Err(SkillsServiceError::InvalidArgument(format!(
                "unsupported featured scope: {scope}"
            )));
        }
        self.repository
            .list_public_featured_shelves(tenant_id, scope)
            .await
    }

    /// Imports one public-market featured shelf into the caller's
    /// organization under the same shelf code. Members are remapped to the
    /// organization's own package keys: an existing organization package is
    /// reused, a missing member whose public-market package is active is
    /// cloned into the organization first, and an unresolvable member is
    /// dropped. The resulting shelf must keep its kind's member rule (an
    /// `item` shelf holds exactly one member; a collection holds at least
    /// one); a shelf code already owned by the organization conflicts.
    pub async fn import_public_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        scope: &str,
        shelf_code: &str,
    ) -> SkillsResult<FeaturedShelfAdminRecord> {
        if organization_id == 0 {
            return Err(SkillsServiceError::OrganizationScopeRequired(
                "importing a public featured shelf requires an ORGANIZATION login".to_string(),
            ));
        }
        if !FEATURED_SCOPES.contains(&scope) {
            return Err(SkillsServiceError::InvalidArgument(format!(
                "unsupported featured scope: {scope}"
            )));
        }
        let shelf_code = shelf_code.trim();
        if shelf_code.is_empty() {
            return Err(SkillsServiceError::InvalidArgument(
                "shelfCode is required".to_string(),
            ));
        }
        let source = self
            .repository
            .get_public_featured_shelf(tenant_id, scope, shelf_code)
            .await?;
        let existing = self
            .repository
            .list_featured_shelves_admin(tenant_id, organization_id, scope)
            .await?;
        if existing
            .iter()
            .any(|shelf| shelf.shelf.shelf_code == shelf_code)
        {
            return Err(SkillsServiceError::Conflict(format!(
                "featured shelf already exists in this organization: {shelf_code}"
            )));
        }
        let mut members = Vec::new();
        for member in &source.shelf.items {
            let own = self
                .repository
                .get_organization_skill_package_by_key(tenant_id, organization_id, &member.item_key)
                .await?;
            if own.is_none() {
                match self
                    .repository
                    .get_public_skill_package_by_key(tenant_id, &member.item_key)
                    .await
                {
                    Ok(public_package) if public_package.status == SkillLifecycleStatus::Active => {
                        let clone = SkillPackageRecord {
                            id: 0,
                            uuid: String::new(),
                            tenant_id,
                            organization_id,
                            owner_user_id: operator_id,
                            skill_key: public_package.skill_key.clone(),
                            package_key: public_package.package_key.clone(),
                            code: public_package.code.clone(),
                            display_name: public_package.display_name.clone(),
                            summary: public_package.summary.clone(),
                            description: public_package.description.clone(),
                            categories: public_package.categories.clone(),
                            tags: public_package.tags.clone(),
                            allowed_role_codes: public_package.allowed_role_codes.clone(),
                            cover_ref: public_package.cover_ref.clone(),
                            screenshot_refs: public_package.screenshot_refs.clone(),
                            status: SkillLifecycleStatus::Active,
                            visibility: SkillVisibility::Organization,
                            featured: false,
                            sort_weight: 0,
                            version: 0,
                            created_at: String::new(),
                            updated_at: String::new(),
                            deleted_at: None,
                        };
                        validation::validate_skill_package_record(&clone)?;
                        match self
                            .repository
                            .import_public_skill_package(
                                clone,
                                public_package.tenant_id,
                                public_package.id,
                            )
                            .await
                        {
                            Ok(_) => {}
                            Err(SkillsServiceError::Conflict(_)) => {
                                // A concurrent import already created the
                                // organization copy; the member key resolves.
                            }
                            Err(error) => return Err(error),
                        }
                    }
                    Ok(_) | Err(SkillsServiceError::NotFound(_)) => {
                        // Not an active public package: the member cannot
                        // resolve in the target organization and is dropped.
                        continue;
                    }
                    Err(error) => return Err(error),
                }
            }
            members.push(featured::FeaturedShelfMemberCommand {
                item_key: member.item_key.clone(),
                sort_order: member.sort_order,
                install_with_collection: member.install_with_collection,
                display_name: member.display_name.clone(),
                display_description: member.display_description.clone(),
            });
        }
        if members.is_empty() || (source.shelf.kind == "item" && members.len() != 1) {
            return Err(SkillsServiceError::InvalidArgument(
                "public featured shelf has no importable members".to_string(),
            ));
        }
        let command = featured::UpsertFeaturedShelfCommand {
            scope: scope.to_string(),
            shelf_code: shelf_code.to_string(),
            kind: source.shelf.kind.clone(),
            title: source.shelf.title.clone(),
            description: source.shelf.description.clone(),
            title_locales: source.shelf.title_locales.clone(),
            description_locales: source.shelf.description_locales.clone(),
            artwork_url: source.shelf.artwork_url.clone(),
            sort_order: source.shelf.sort_order,
            visibility: Some(source.visibility.clone()),
            allowed_role_codes: source.allowed_role_codes.clone(),
            members,
        };
        self.upsert_featured_shelf(tenant_id, organization_id, operator_id, &command)
            .await
    }

    /// Tenant-wide bulk category enable/disable. `target_status` is `1`
    /// (enable) or `0` (disable); the source is the opposite value, so
    /// drafts-equivalent rows outside the pair never move.
    pub async fn set_skill_categories_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_type: Option<&str>,
        target_status: i16,
    ) -> SkillsResult<u64> {
        let source_status = match target_status {
            1 => 0,
            0 => 1,
            _ => {
                return Err(SkillsServiceError::InvalidArgument(
                    "target status must be 0 (disabled) or 1 (active)".to_string(),
                ));
            }
        };
        self.repository
            .set_skill_categories_status(
                tenant_id,
                organization_id,
                category_type,
                source_status,
                target_status,
            )
            .await
    }

    pub async fn create_category(
        &self,
        record: SkillCategoryRecord,
    ) -> SkillsResult<SkillCategoryRecord> {
        validation::validate_category_record(&record)?;
        if record.id != 0 {
            return Err(SkillsServiceError::InvalidArgument(
                "new category id must be zero".to_string(),
            ));
        }
        let categories = self
            .categories_for_type(
                record.tenant_id,
                record.organization_id,
                record.category_type.as_str(),
            )
            .await?;
        validation::validate_category_placement(&categories, 0, record.parent_id)?;
        let mut record = record;
        record.tags = validation::normalize_category_tags(&record.tags);
        record.attributes = validation::normalize_category_attributes(record.attributes);
        self.repository.upsert_category(record).await
    }

    pub async fn update_category(
        &self,
        record: SkillCategoryRecord,
    ) -> SkillsResult<SkillCategoryRecord> {
        validation::validate_category_record(&record)?;
        if record.id == 0 || record.version == 0 {
            return Err(SkillsServiceError::InvalidArgument(
                "existing category id and version are required".to_string(),
            ));
        }
        let categories = self
            .categories_for_type(
                record.tenant_id,
                record.organization_id,
                record.category_type.as_str(),
            )
            .await?;
        validation::validate_category_placement(&categories, record.id, record.parent_id)?;
        let mut record = record;
        record.tags = validation::normalize_category_tags(&record.tags);
        record.attributes = validation::normalize_category_attributes(record.attributes);
        self.repository.upsert_category(record).await
    }

    /// Soft-deletes one category.
    ///
    /// A category that still owns a subtree or that skills reference is
    /// refused so no skill is left filed under a code the admin can no longer
    /// resolve.
    pub async fn delete_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_id: u64,
    ) -> SkillsResult<SkillCategoryRecord> {
        let record = self
            .repository
            .get_category(tenant_id, organization_id, category_id)
            .await?;
        let categories = self
            .owned_categories_for_type(tenant_id, organization_id, record.category_type.as_str())
            .await?;
        let descendants = validation::descendant_category_ids(&categories, category_id);
        let referenced = self
            .repository
            .count_skills_in_category(tenant_id, organization_id, category_id)
            .await?;
        if referenced > 0 || !descendants.is_empty() {
            return Err(SkillsServiceError::InvalidArgument(format!(
                "category {category_id} is still referenced by {referenced} skill(s) and {} descendant categor(ies)",
                descendants.len()
            )));
        }
        self.repository
            .delete_category(tenant_id, organization_id, category_id)
            .await
    }

    /// Moves one category one position up or down among its siblings.
    pub async fn move_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_id: u64,
        direction: SkillCategoryMoveDirection,
    ) -> SkillsResult<()> {
        let record = self
            .repository
            .get_category(tenant_id, organization_id, category_id)
            .await?;
        let categories = self
            .owned_categories_for_type(tenant_id, organization_id, record.category_type.as_str())
            .await?;
        let mut siblings = categories
            .iter()
            .filter(|candidate| candidate.parent_id == record.parent_id)
            .cloned()
            .collect::<Vec<_>>();
        siblings.sort_by(|left, right| {
            left.sort_weight
                .cmp(&right.sort_weight)
                .then_with(|| right.created_at.cmp(&left.created_at))
                .then_with(|| right.id.cmp(&left.id))
        });
        let index = siblings
            .iter()
            .position(|candidate| candidate.id == category_id)
            .ok_or_else(|| SkillsServiceError::NotFound(format!("skill category {category_id}")))?;
        let target = match direction {
            SkillCategoryMoveDirection::Up => index.checked_sub(1).ok_or_else(|| {
                SkillsServiceError::InvalidArgument(format!(
                    "category {category_id} is already first among its siblings"
                ))
            })?,
            SkillCategoryMoveDirection::Down => {
                if index + 1 >= siblings.len() {
                    return Err(SkillsServiceError::InvalidArgument(format!(
                        "category {category_id} is already last among its siblings"
                    )));
                }
                index + 1
            }
        };
        siblings.swap(index, target);
        let orders = siblings
            .iter()
            .enumerate()
            .map(|(position, sibling)| {
                (
                    sibling.id,
                    i32::try_from(position)
                        .unwrap_or(i32::MAX)
                        .saturating_mul(10),
                )
            })
            .collect::<Vec<_>>();
        self.repository
            .apply_category_order(tenant_id, organization_id, &orders)
            .await
    }

    /// Loads every category of one taxonomy type in the resolved login scope,
    /// including hidden rows. An ORGANIZATION login reads its own organization's
    /// categories; a TENANT login reads the tenant-global (`organization_id = 0`)
    /// categories. Category reads never merge another tier.
    async fn categories_for_type(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_type: &str,
    ) -> SkillsResult<Vec<SkillCategoryRecord>> {
        let params = OffsetListPageParams {
            page: 1,
            page_size: 10_000,
            offset: 0,
        };
        let (categories, _) = self
            .repository
            .list_categories_page(
                tenant_id,
                organization_id,
                category_type,
                params,
                None,
                false,
                None,
            )
            .await?;
        Ok(categories)
    }

    /// Categories of one taxonomy type owned by the resolved login scope.
    /// Sibling ordering and the descendant check operate on the same exact
    /// tenant + organization tier that the category reads return.
    async fn owned_categories_for_type(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_type: &str,
    ) -> SkillsResult<Vec<SkillCategoryRecord>> {
        let categories = self
            .categories_for_type(tenant_id, organization_id, category_type)
            .await?;
        Ok(categories
            .into_iter()
            .filter(|category| {
                category.tenant_id == tenant_id && category.organization_id == organization_id
            })
            .collect())
    }

    pub async fn list_capabilities_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        params: OffsetListPageParams,
        keyword: Option<&str>,
    ) -> SkillsResult<(Vec<SkillCapabilityRecord>, i64)> {
        self.repository
            .list_capabilities_page(tenant_id, organization_id, params, keyword)
            .await
    }

    pub async fn get_capability(
        &self,
        tenant_id: u64,
        organization_id: u64,
        capability_id: u64,
    ) -> SkillsResult<SkillCapabilityRecord> {
        self.repository
            .get_capability(tenant_id, organization_id, capability_id)
            .await
    }

    pub async fn create_capability(
        &self,
        record: SkillCapabilityRecord,
    ) -> SkillsResult<SkillCapabilityRecord> {
        validation::validate_capability_record(&record)?;
        if record.id != 0 {
            return Err(SkillsServiceError::InvalidArgument(
                "new capability id must be zero".to_string(),
            ));
        }
        self.repository.upsert_capability(record).await
    }

    pub async fn update_capability(
        &self,
        record: SkillCapabilityRecord,
    ) -> SkillsResult<SkillCapabilityRecord> {
        validation::validate_capability_record(&record)?;
        if record.id == 0 || record.version == 0 {
            return Err(SkillsServiceError::InvalidArgument(
                "existing capability id and version are required".to_string(),
            ));
        }
        self.repository.upsert_capability(record).await
    }

    pub async fn list_artifacts_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_id: u64,
        params: OffsetListPageParams,
    ) -> SkillsResult<(Vec<SkillArtifactRecord>, i64)> {
        self.repository
            .list_artifacts_page(tenant_id, organization_id, package_id, params)
            .await
    }

    pub async fn get_artifact(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_id: u64,
        artifact_id: u64,
    ) -> SkillsResult<SkillArtifactRecord> {
        if package_id == 0 || artifact_id == 0 {
            return Err(SkillsServiceError::InvalidArgument(
                "package_id and artifact_id must be positive Snowflake ids".to_string(),
            ));
        }
        self.repository
            .get_artifact(tenant_id, organization_id, package_id, artifact_id)
            .await
    }

    pub async fn list_installable_artifacts_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        package_id: u64,
        params: OffsetListPageParams,
    ) -> SkillsResult<(Vec<SkillArtifactRecord>, i64)> {
        self.repository
            .list_installable_artifacts_page(
                tenant_id,
                organization_id,
                user_id,
                package_id,
                params,
            )
            .await
    }

    pub async fn create_artifact(
        &self,
        tenant_id: u64,
        organization_id: u64,
        artifact: SkillArtifactRecord,
    ) -> SkillsResult<SkillArtifactRecord> {
        validation::validate_artifact_record(&artifact)?;
        if artifact.tenant_id != tenant_id {
            return Err(SkillsServiceError::InvalidArgument(
                "artifact tenant_id must match the caller tenant".to_string(),
            ));
        }
        self.repository
            .create_artifact(tenant_id, organization_id, artifact)
            .await
    }

    pub async fn install_skill(
        &self,
        record: SkillInstallationRecord,
    ) -> SkillsResult<SkillInstallationRecord> {
        validation::validate_installation_record(&record)?;
        self.repository.install_skill(record).await
    }

    pub async fn get_installation(
        &self,
        tenant_id: u64,
        organization_id: u64,
        subject_kind: &str,
        subject_id: u64,
        installation_id: u64,
    ) -> SkillsResult<SkillInstallationRecord> {
        validation::validate_installation_subject(subject_kind, subject_id)?;
        if installation_id == 0 {
            return Err(SkillsServiceError::InvalidArgument(
                "installation_id must be a positive Snowflake id".to_string(),
            ));
        }
        self.repository
            .get_installation(
                tenant_id,
                organization_id,
                subject_kind,
                subject_id,
                installation_id,
            )
            .await
    }

    pub async fn update_installation(
        &self,
        record: SkillInstallationRecord,
    ) -> SkillsResult<SkillInstallationRecord> {
        validation::validate_installation_record(&record)?;
        let status = SkillInstallationStatus::parse(&record.install_status).ok_or_else(|| {
            SkillsServiceError::InvalidArgument(
                "install_status must be installed, disabled, or removed".to_string(),
            )
        })?;
        if record.enabled != status.enabled() {
            return Err(SkillsServiceError::InvalidArgument(
                "enabled must be true only for an installed skill".to_string(),
            ));
        }
        self.repository.update_installation(record).await
    }

    pub async fn list_installations_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        subject_kind: &str,
        subject_id: u64,
        params: OffsetListPageParams,
    ) -> SkillsResult<(Vec<SkillInstallationRecord>, i64)> {
        validation::validate_installation_subject(subject_kind, subject_id)?;
        self.repository
            .list_installations_page(tenant_id, organization_id, subject_kind, subject_id, params)
            .await
    }
}
