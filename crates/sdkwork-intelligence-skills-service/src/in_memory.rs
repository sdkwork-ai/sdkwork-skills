//! Deterministic in-memory [`SkillsRepository`] for tests and local curation
//! work.
//!
//! The store implements the featured-shelf surface in full, because curation is
//! what a catalog test exercises without a database. Every other repository
//! operation reports that the double does not implement it, so a test that
//! reaches an unexpected path fails loudly instead of reading an empty record.

use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use sdkwork_featured_contract::FeaturedShelfRecord;
use sdkwork_skills_contract::{
    SkillArtifactRecord, SkillCapabilityRecord, SkillCategoryRecord, SkillInstallationRecord,
    SkillPackageRecord, SkillRecord, VisibilityPolicyRecord,
};
use sdkwork_utils_rust::data_visibility::VisibilityFilter;
use sdkwork_utils_rust::{CatalogViewFilter, OffsetListPageParams};

use crate::featured::{
    command_members_in_order, FeaturedShelfAdminRecord, UpsertFeaturedShelfCommand,
};
use crate::{SkillsRepository, SkillsResult, SkillsServiceError};

/// In-memory repository double that owns curated shelves.
#[derive(Default)]
pub struct InMemorySkillsRepository {
    state: Mutex<InMemoryState>,
}

#[derive(Default)]
struct InMemoryState {
    /// Curated shelves by `(tenant, scope)`, each with its members.
    featured_shelves: HashMap<(u64, String), Vec<FeaturedShelfAdminRecord>>,
    next_id: u64,
}

impl InMemorySkillsRepository {
    pub fn new() -> Self {
        Self::default()
    }

    /// Seeds one scope's curated shelves as consuming surfaces see them.
    pub fn seed_featured_shelves(
        &self,
        tenant_id: u64,
        scope: &str,
        shelves: Vec<FeaturedShelfRecord>,
    ) {
        let mut state = self.state.lock().expect("in-memory skills store poisoned");
        state.featured_shelves.insert(
            (tenant_id, scope.to_string()),
            shelves
                .into_iter()
                .map(|shelf| FeaturedShelfAdminRecord {
                    shelf,
                    visibility: "public".to_string(),
                    allowed_role_codes: Vec::new(),
                })
                .collect(),
        );
    }

    fn allocate_id(state: &mut InMemoryState) -> String {
        state.next_id = state.next_id.saturating_add(1);
        state.next_id.to_string()
    }
}

/// Every catalog operation outside featured curation is intentionally absent.
fn unsupported<T>(operation: &str) -> SkillsResult<T> {
    Err(SkillsServiceError::Repository(format!(
        "the in-memory skills repository does not implement {operation}"
    )))
}

#[async_trait]
impl SkillsRepository for InMemorySkillsRepository {
    async fn list_skill_packages_page(
        &self,
        _tenant_id: u64,
        _params: OffsetListPageParams,
        _keyword: Option<&str>,
        _filter: &CatalogViewFilter,
        _lifecycle_status: Option<sdkwork_skills_contract::SkillLifecycleStatus>,
    ) -> SkillsResult<(Vec<SkillPackageRecord>, i64)> {
        unsupported("list_skill_packages_page")
    }

    async fn list_owned_skill_packages_page(
        &self,
        _tenant_id: u64,
        _owner_user_id: u64,
        _params: OffsetListPageParams,
        _keyword: Option<&str>,
    ) -> SkillsResult<(Vec<SkillPackageRecord>, i64)> {
        unsupported("list_owned_skill_packages_page")
    }

    async fn get_skill_package(
        &self,
        _tenant_id: u64,
        _package_id: u64,
    ) -> SkillsResult<SkillPackageRecord> {
        unsupported("get_skill_package")
    }

    async fn list_marketplace_skill_packages_page(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _user_id: u64,
        _params: OffsetListPageParams,
        _keyword: Option<&str>,
        _filter: &CatalogViewFilter,
        _visibility: &VisibilityFilter,
    ) -> SkillsResult<(Vec<SkillPackageRecord>, i64)> {
        unsupported("list_marketplace_skill_packages_page")
    }

    async fn get_marketplace_skill_package(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _user_id: u64,
        _package_id: u64,
        _visibility: &VisibilityFilter,
    ) -> SkillsResult<SkillPackageRecord> {
        unsupported("get_marketplace_skill_package")
    }

    async fn create_skill_package(
        &self,
        _package: SkillPackageRecord,
        _initial_artifact: SkillArtifactRecord,
    ) -> SkillsResult<SkillPackageRecord> {
        unsupported("create_skill_package")
    }

    async fn update_skill_package(
        &self,
        _package: SkillPackageRecord,
    ) -> SkillsResult<SkillPackageRecord> {
        unsupported("update_skill_package")
    }

    async fn delete_skill_package(&self, _tenant_id: u64, _package_id: u64) -> SkillsResult<()> {
        unsupported("delete_skill_package")
    }

    async fn has_published_artifact(&self, _tenant_id: u64, _package_id: u64) -> SkillsResult<bool> {
        unsupported("has_published_artifact")
    }

    async fn set_skill_packages_status(
        &self,
        _tenant_id: u64,
        _source_status: sdkwork_skills_contract::SkillLifecycleStatus,
        _target_status: sdkwork_skills_contract::SkillLifecycleStatus,
    ) -> SkillsResult<u64> {
        unsupported("set_skill_packages_status")
    }

    async fn list_skills_page(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _user_id: u64,
        _params: OffsetListPageParams,
        _keyword: Option<&str>,
        _filter: &CatalogViewFilter,
        _visibility: &VisibilityFilter,
    ) -> SkillsResult<(Vec<SkillRecord>, i64)> {
        unsupported("list_skills_page")
    }

    async fn get_skill(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _user_id: u64,
        _skill_key: &str,
        _visibility: &VisibilityFilter,
    ) -> SkillsResult<SkillRecord> {
        unsupported("get_skill")
    }

    async fn get_visibility_policy(&self, _tenant_id: u64) -> SkillsResult<VisibilityPolicyRecord> {
        Ok(VisibilityPolicyRecord {
            role_restriction_enabled: false,
            version: 1,
            updated_at: String::new(),
            updated_by: 0,
        })
    }

    async fn update_visibility_policy(
        &self,
        _tenant_id: u64,
        role_restriction_enabled: bool,
        _expected_version: u64,
        updated_by: u64,
    ) -> SkillsResult<VisibilityPolicyRecord> {
        Ok(VisibilityPolicyRecord {
            role_restriction_enabled,
            version: 2,
            updated_at: String::new(),
            updated_by,
        })
    }

    async fn get_category(
        &self,
        _tenant_id: u64,
        _category_id: u64,
    ) -> SkillsResult<SkillCategoryRecord> {
        unsupported("get_category")
    }

    async fn list_featured_shelves(
        &self,
        tenant_id: u64,
        scope: &str,
    ) -> SkillsResult<Vec<FeaturedShelfRecord>> {
        Ok(self
            .list_featured_shelves_admin(tenant_id, scope)
            .await?
            .into_iter()
            .map(|record| record.shelf)
            .collect())
    }

    async fn list_featured_shelves_admin(
        &self,
        tenant_id: u64,
        scope: &str,
    ) -> SkillsResult<Vec<FeaturedShelfAdminRecord>> {
        let state = self.state.lock().expect("in-memory skills store poisoned");
        Ok(state
            .featured_shelves
            .get(&(tenant_id, scope.to_string()))
            .cloned()
            .unwrap_or_default())
    }

    async fn upsert_featured_shelf(
        &self,
        tenant_id: u64,
        _operator_id: u64,
        command: &UpsertFeaturedShelfCommand,
    ) -> SkillsResult<FeaturedShelfAdminRecord> {
        let mut state = self.state.lock().expect("in-memory skills store poisoned");
        let key = (tenant_id, command.scope.clone());
        // Take the shelf list out of the map so the new id counter stays
        // borrow-free while the record is assembled.
        let mut shelves = state.featured_shelves.remove(&key).unwrap_or_default();
        let existing = shelves
            .iter()
            .position(|record| record.shelf.shelf_code == command.shelf_code);
        let (id, uuid) = match existing {
            Some(index) => (
                shelves[index].shelf.id.clone(),
                shelves[index].shelf.uuid.clone(),
            ),
            None => (
                Self::allocate_id(&mut state),
                format!("featured.{}.{}", command.scope, command.shelf_code),
            ),
        };
        let record = FeaturedShelfAdminRecord {
            shelf: FeaturedShelfRecord {
                id,
                uuid,
                shelf_code: command.shelf_code.trim().to_string(),
                scope: command.scope.clone(),
                kind: command.kind.clone(),
                title: command.title.trim().to_string(),
                description: command.description.clone(),
                title_locales: command.title_locales.clone(),
                description_locales: command.description_locales.clone(),
                artwork_url: command.artwork_url.clone(),
                sort_order: command.sort_order,
                items: command_members_in_order(command),
            },
            visibility: command
                .visibility
                .clone()
                .unwrap_or_else(|| "public".to_string()),
            allowed_role_codes: sdkwork_skills_contract::normalize_allowed_role_codes(
                &command.allowed_role_codes,
            ),
        };
        match existing {
            Some(index) => shelves[index] = record.clone(),
            None => shelves.push(record.clone()),
        }
        shelves.sort_by(|left, right| {
            left.shelf
                .sort_order
                .cmp(&right.shelf.sort_order)
                .then_with(|| left.shelf.shelf_code.cmp(&right.shelf.shelf_code))
        });
        state.featured_shelves.insert(key, shelves);
        Ok(record)
    }

    async fn delete_featured_shelf(
        &self,
        tenant_id: u64,
        scope: &str,
        shelf_code: &str,
    ) -> SkillsResult<()> {
        let mut state = self.state.lock().expect("in-memory skills store poisoned");
        if let Some(shelves) = state
            .featured_shelves
            .get_mut(&(tenant_id, scope.to_string()))
        {
            // Members live inside the shelf record, so dropping the shelf drops
            // the whole member set with it.
            shelves.retain(|record| record.shelf.shelf_code != shelf_code);
        }
        Ok(())
    }

    async fn list_categories_page(
        &self,
        _tenant_id: u64,
        _category_type: &str,
        _params: OffsetListPageParams,
        _keyword: Option<&str>,
        _visible_only: bool,
        _status: Option<i16>,
    ) -> SkillsResult<(Vec<SkillCategoryRecord>, i64)> {
        unsupported("list_categories_page")
    }

    async fn set_skill_categories_status(
        &self,
        _tenant_id: u64,
        _category_type: Option<&str>,
        _source_status: i16,
        _target_status: i16,
    ) -> SkillsResult<u64> {
        unsupported("set_skill_categories_status")
    }

    async fn upsert_category(
        &self,
        _record: SkillCategoryRecord,
    ) -> SkillsResult<SkillCategoryRecord> {
        unsupported("upsert_category")
    }

    async fn delete_category(
        &self,
        _tenant_id: u64,
        _category_id: u64,
    ) -> SkillsResult<SkillCategoryRecord> {
        unsupported("delete_category")
    }

    async fn apply_category_order(
        &self,
        _tenant_id: u64,
        _orders: &[(u64, i32)],
    ) -> SkillsResult<()> {
        unsupported("apply_category_order")
    }

    async fn count_skills_in_category(
        &self,
        _tenant_id: u64,
        _category_id: u64,
    ) -> SkillsResult<i64> {
        unsupported("count_skills_in_category")
    }

    async fn list_capabilities_page(
        &self,
        _tenant_id: u64,
        _params: OffsetListPageParams,
        _keyword: Option<&str>,
    ) -> SkillsResult<(Vec<SkillCapabilityRecord>, i64)> {
        unsupported("list_capabilities_page")
    }

    async fn get_capability(
        &self,
        _tenant_id: u64,
        _capability_id: u64,
    ) -> SkillsResult<SkillCapabilityRecord> {
        unsupported("get_capability")
    }

    async fn upsert_capability(
        &self,
        _record: SkillCapabilityRecord,
    ) -> SkillsResult<SkillCapabilityRecord> {
        unsupported("upsert_capability")
    }

    async fn list_artifacts_page(
        &self,
        _tenant_id: u64,
        _package_id: u64,
        _params: OffsetListPageParams,
    ) -> SkillsResult<(Vec<SkillArtifactRecord>, i64)> {
        unsupported("list_artifacts_page")
    }

    async fn get_artifact(
        &self,
        _tenant_id: u64,
        _package_id: u64,
        _artifact_id: u64,
    ) -> SkillsResult<SkillArtifactRecord> {
        unsupported("get_artifact")
    }

    async fn list_installable_artifacts_page(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _user_id: u64,
        _package_id: u64,
        _params: OffsetListPageParams,
    ) -> SkillsResult<(Vec<SkillArtifactRecord>, i64)> {
        unsupported("list_installable_artifacts_page")
    }

    async fn create_artifact(
        &self,
        _artifact: SkillArtifactRecord,
    ) -> SkillsResult<SkillArtifactRecord> {
        unsupported("create_artifact")
    }

    async fn install_skill(
        &self,
        _record: SkillInstallationRecord,
    ) -> SkillsResult<SkillInstallationRecord> {
        unsupported("install_skill")
    }

    async fn get_installation(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _subject_kind: &str,
        _subject_id: u64,
        _installation_id: u64,
    ) -> SkillsResult<SkillInstallationRecord> {
        unsupported("get_installation")
    }

    async fn update_installation(
        &self,
        _record: SkillInstallationRecord,
    ) -> SkillsResult<SkillInstallationRecord> {
        unsupported("update_installation")
    }

    async fn list_installations_page(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _subject_kind: &str,
        _subject_id: u64,
        _params: OffsetListPageParams,
    ) -> SkillsResult<(Vec<SkillInstallationRecord>, i64)> {
        unsupported("list_installations_page")
    }
}
