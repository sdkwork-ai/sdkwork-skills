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
    PublicMarketPublicationRecord, SkillArtifactRecord, SkillCapabilityRecord,
    SkillCategoryRecord, SkillInstallationRecord, SkillPackageRecord, SkillPackageSummary,
    SkillRecord, SkillVisibility, VisibilityPolicyRecord,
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
    /// Curated shelves by `(tenant, organization, scope)`, each with its members.
    featured_shelves: HashMap<(u64, u64, String), Vec<FeaturedShelfAdminRecord>>,
    /// Last policy written per `(tenant, organization)`; absent means the default (off, v1).
    visibility_policies: HashMap<(u64, u64), VisibilityPolicyRecord>,
    /// Active packages the catalogue can resolve by `package_key`.
    catalog_packages: HashMap<(u64, String), CatalogPackageAccess>,
    /// Full package rows seeded for public-market import tests.
    packages: Vec<SkillPackageRecord>,
    /// Artifact rows seeded for public-market import tests.
    artifacts: Vec<SkillArtifactRecord>,
    /// Catalog skill rows seeded for public-market list tests.
    skills: Vec<SkillRecord>,
    /// Active public-market publications keyed by exact source scope and id.
    public_market_publications: HashMap<(u64, u64, u64), PublicMarketPublicationRecord>,
    next_id: u64,
}

struct CatalogPackageAccess {
    organization_id: u64,
    owner_user_id: u64,
    visibility: SkillVisibility,
    allowed_role_codes: Vec<String>,
}

impl InMemorySkillsRepository {
    pub fn new() -> Self {
        Self::default()
    }

    /// Seeds one scope's curated shelves as consuming surfaces see them.
    pub fn seed_featured_shelves(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
        shelves: Vec<FeaturedShelfRecord>,
    ) {
        let mut state = self.state.lock().expect("in-memory skills store poisoned");
        state.featured_shelves.insert(
            (tenant_id, organization_id, scope.to_string()),
            shelves
                .into_iter()
                .map(|shelf| FeaturedShelfAdminRecord {
                    shelf,
                    visibility: "public".to_string(),
                    allowed_role_codes: Vec::new(),
                    organization_id,
                    created_by: 0,
                })
                .collect(),
        );
    }

    /// Seeds one active marketplace package for featured-member visibility
    /// tests. The caller chooses the audience lane and role grants.
    pub fn seed_catalog_package(
        &self,
        tenant_id: u64,
        package_key: &str,
        visibility: SkillVisibility,
        organization_id: u64,
        owner_user_id: u64,
        allowed_role_codes: &[String],
    ) {
        let mut state = self.state.lock().expect("in-memory skills store poisoned");
        state.catalog_packages.insert(
            (tenant_id, package_key.to_string()),
            CatalogPackageAccess {
                organization_id,
                owner_user_id,
                visibility,
                allowed_role_codes: sdkwork_skills_contract::normalize_allowed_role_codes(
                    allowed_role_codes,
                ),
            },
        );
    }

    /// Seeds one full package row for public-market import tests.
    pub fn seed_package(&self, record: SkillPackageRecord) {
        let mut state = self.state.lock().expect("in-memory skills store poisoned");
        state.packages.push(record);
    }

    /// Seeds one artifact row for public-market import tests.
    pub fn seed_artifact(&self, record: SkillArtifactRecord) {
        let mut state = self.state.lock().expect("in-memory skills store poisoned");
        state.artifacts.push(record);
    }

    /// Seeds one catalog skill row for public-market list tests.
    pub fn seed_skill(&self, record: SkillRecord) {
        let mut state = self.state.lock().expect("in-memory skills store poisoned");
        state.skills.push(record);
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
        _organization_id: u64,
        _params: OffsetListPageParams,
        _keyword: Option<&str>,
        _filter: &CatalogViewFilter,
        _lifecycle_status: Option<sdkwork_skills_contract::SkillLifecycleStatus>,
    ) -> SkillsResult<(Vec<SkillPackageRecord>, i64)> {
        unsupported("list_skill_packages_page")
    }

    async fn summarize_skill_packages(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _keyword: Option<&str>,
        _filter: &CatalogViewFilter,
        _lifecycle_status: Option<sdkwork_skills_contract::SkillLifecycleStatus>,
    ) -> SkillsResult<SkillPackageSummary> {
        unsupported("summarize_skill_packages")
    }

    async fn list_owned_skill_packages_page(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _owner_user_id: u64,
        _params: OffsetListPageParams,
        _keyword: Option<&str>,
    ) -> SkillsResult<(Vec<SkillPackageRecord>, i64)> {
        unsupported("list_owned_skill_packages_page")
    }

    async fn get_skill_package(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_id: u64,
    ) -> SkillsResult<SkillPackageRecord> {
        let state = self.state.lock().expect("in-memory skills store poisoned");
        state
            .packages
            .iter()
            .find(|package| {
                package.tenant_id == tenant_id
                    && package.organization_id == organization_id
                    && package.id == package_id
                    && package.deleted_at.is_none()
            })
            .cloned()
            .ok_or_else(|| {
                SkillsServiceError::NotFound(format!("skill package {package_id}"))
            })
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

    async fn catalog_skill_package_visible(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        package_key: &str,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<bool> {
        let state = self.state.lock().expect("in-memory skills store poisoned");
        let Some(package) = state
            .catalog_packages
            .get(&(tenant_id, package_key.to_string()))
        else {
            return Ok(false);
        };
        let lane_visible = match package.visibility {
            SkillVisibility::Tenant | SkillVisibility::Public => true,
            SkillVisibility::Organization => package.organization_id == organization_id,
            SkillVisibility::Private => package.owner_user_id == user_id,
        };
        let role_restricted = package
            .allowed_role_codes
            .iter()
            .any(|code| !code.trim().is_empty());
        Ok(lane_visible && visibility.allows_record(role_restricted, &package.allowed_role_codes))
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

    async fn delete_skill_package(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _package_id: u64,
    ) -> SkillsResult<()> {
        unsupported("delete_skill_package")
    }

    async fn has_published_artifact(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _package_id: u64,
    ) -> SkillsResult<bool> {
        unsupported("has_published_artifact")
    }

    async fn set_skill_packages_status(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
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

    async fn list_public_skills_page(
        &self,
        tenant_id: u64,
        _user_id: u64,
        params: OffsetListPageParams,
        keyword: Option<&str>,
        filter: &CatalogViewFilter,
        visibility: &VisibilityFilter,
    ) -> SkillsResult<(Vec<SkillRecord>, i64)> {
        let state = self.state.lock().expect("in-memory skills store poisoned");
        let keyword = keyword.unwrap_or_default().to_ascii_lowercase();
        let mut items: Vec<SkillRecord> = state
            .skills
            .iter()
            .filter(|skill| {
                let tenant_global_tier = skill.tenant_id == tenant_id && skill.organization_id == 0;
                let platform_global_tier = skill.tenant_id == 0 && skill.organization_id == 0;
                (tenant_global_tier || platform_global_tier)
                    && skill.deleted_at.is_none()
                    && skill.enabled
                    && (keyword.is_empty()
                        || skill.name.to_ascii_lowercase().contains(&keyword)
                        || skill.skill_key.to_ascii_lowercase().contains(&keyword)
                        || skill
                            .summary
                            .as_deref()
                            .unwrap_or_default()
                            .to_ascii_lowercase()
                            .contains(&keyword))
                    && filter.allows_any_category(&skill.categories)
                    && visibility.allows_record(
                        !skill.allowed_role_codes.is_empty(),
                        &skill.allowed_role_codes,
                    )
            })
            .cloned()
            .collect();
        items.sort_by(|left, right| {
            right
                .featured
                .cmp(&left.featured)
                .then_with(|| right.created_at.cmp(&left.created_at))
                .then_with(|| right.id.cmp(&left.id))
        });
        let total = items.len() as i64;
        let page: Vec<SkillRecord> = items
            .into_iter()
            .skip(params.offset.max(0) as usize)
            .take(params.page_size.max(0) as usize)
            .collect();
        Ok((page, total))
    }

    async fn get_public_skill_package(
        &self,
        tenant_id: u64,
        package_id: u64,
    ) -> SkillsResult<SkillPackageRecord> {
        let state = self.state.lock().expect("in-memory skills store poisoned");
        state
            .packages
            .iter()
            .filter(|package| package.id == package_id && package.deleted_at.is_none())
            .find(|package| {
                (package.tenant_id == tenant_id && package.organization_id == 0)
                    || (package.tenant_id == 0 && package.organization_id == 0)
            })
            .cloned()
            .ok_or_else(|| SkillsServiceError::NotFound(format!("skill package {package_id}")))
    }

    async fn import_public_skill_package(
        &self,
        package: SkillPackageRecord,
        source_tenant_id: u64,
        source_package_id: u64,
    ) -> SkillsResult<SkillPackageRecord> {
        let mut state = self.state.lock().expect("in-memory skills store poisoned");
        let source_artifacts: Vec<SkillArtifactRecord> = state
            .artifacts
            .iter()
            .filter(|artifact| {
                artifact.package_id == source_package_id
                    && artifact.tenant_id == source_tenant_id
                    && artifact.status != sdkwork_skills_contract::SkillArtifactStatus::Yanked
            })
            .cloned()
            .collect();
        if source_artifacts.is_empty() {
            return Err(SkillsServiceError::InvalidArgument(
                "public skill package has no importable artifact".to_string(),
            ));
        }
        if !source_artifacts.iter().any(|artifact| {
            artifact.status == sdkwork_skills_contract::SkillArtifactStatus::Published
        }) {
            return Err(SkillsServiceError::InvalidArgument(
                "an active package requires a published artifact".to_string(),
            ));
        }
        let conflict = state.packages.iter().any(|existing| {
            existing.tenant_id == package.tenant_id
                && existing.organization_id == package.organization_id
                && existing.deleted_at.is_none()
                && (existing.skill_key == package.skill_key
                    || existing.package_key == package.package_key
                    || existing.code == package.code)
        });
        if conflict {
            return Err(SkillsServiceError::Conflict(format!(
                "skill package already exists in this organization: {}",
                package.package_key
            )));
        }
        state.next_id = state.next_id.saturating_add(1);
        let package_id = state.next_id;
        let mut created = package;
        created.id = package_id;
        created.uuid = format!("in-memory-package-{package_id}");
        created.version = 1;
        if created.created_at.is_empty() {
            created.created_at = "2026-12-25T00:00:00Z".to_string();
        }
        if created.updated_at.is_empty() {
            created.updated_at = created.created_at.clone();
        }
        let mut cloned_artifacts: Vec<SkillArtifactRecord> = Vec::new();
        for mut artifact in source_artifacts {
            state.next_id = state.next_id.saturating_add(1);
            artifact.id = state.next_id;
            artifact.uuid = format!("in-memory-artifact-{}", state.next_id);
            artifact.tenant_id = created.tenant_id;
            artifact.package_id = package_id;
            cloned_artifacts.push(artifact);
        }
        state.artifacts.extend(cloned_artifacts);
        state.packages.push(created.clone());
        Ok(created)
    }

    async fn publish_public_skill_package(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        package_id: u64,
    ) -> SkillsResult<PublicMarketPublicationRecord> {
        let mut state = self.state.lock().expect("in-memory skills store poisoned");
        let source = state
            .packages
            .iter()
            .find(|package| {
                package.tenant_id == tenant_id
                    && package.organization_id == organization_id
                    && package.id == package_id
                    && package.deleted_at.is_none()
            })
            .cloned()
            .ok_or_else(|| SkillsServiceError::NotFound(format!("skill package {package_id}")))?;
        if source.status != sdkwork_skills_contract::SkillLifecycleStatus::Active {
            return Err(SkillsServiceError::InvalidArgument(
                "only an active skill package can be published to the public market".to_string(),
            ));
        }
        if state
            .public_market_publications
            .contains_key(&(tenant_id, organization_id, package_id))
        {
            return Err(SkillsServiceError::Conflict(
                "skill package is already published to the public market".to_string(),
            ));
        }
        let source_artifacts: Vec<SkillArtifactRecord> = state
            .artifacts
            .iter()
            .filter(|artifact| {
                artifact.tenant_id == tenant_id
                    && artifact.package_id == package_id
                    && artifact.status
                        != sdkwork_skills_contract::SkillArtifactStatus::Yanked
            })
            .cloned()
            .collect();
        if source_artifacts.is_empty()
            || !source_artifacts.iter().any(|artifact| {
                artifact.status == sdkwork_skills_contract::SkillArtifactStatus::Published
            })
        {
            return Err(SkillsServiceError::InvalidArgument(
                "an active package requires a published artifact".to_string(),
            ));
        }
        let public_package_conflict = state.packages.iter().any(|package| {
            package.tenant_id == tenant_id
                && package.organization_id == 0
                && package.deleted_at.is_none()
                && (package.skill_key == source.skill_key
                    || package.package_key == source.package_key
                    || package.code == source.code)
        });
        let public_definition_conflict = state.skills.iter().any(|skill| {
            skill.tenant_id == tenant_id
                && skill.organization_id == 0
                && skill.deleted_at.is_none()
                && skill.skill_key == source.skill_key
        });
        if public_package_conflict || public_definition_conflict {
            return Err(SkillsServiceError::Conflict(format!(
                "a public-market skill package already exists for this tenant: {}",
                source.package_key
            )));
        }

        state.next_id = state.next_id.saturating_add(1);
        let public_id = state.next_id;
        let timestamp = "2026-12-25T00:00:00Z".to_string();
        let mut clone = source.clone();
        clone.id = public_id;
        clone.uuid = format!("in-memory-public-package-{public_id}");
        clone.tenant_id = tenant_id;
        clone.organization_id = 0;
        clone.owner_user_id = operator_id;
        clone.status = sdkwork_skills_contract::SkillLifecycleStatus::Active;
        clone.visibility = SkillVisibility::Public;
        clone.featured = false;
        clone.sort_weight = 0;
        clone.version = 1;
        clone.created_at = timestamp.clone();
        clone.updated_at = timestamp.clone();
        clone.deleted_at = None;

        for mut artifact in source_artifacts {
            state.next_id = state.next_id.saturating_add(1);
            artifact.id = state.next_id;
            artifact.uuid = format!("in-memory-public-artifact-{}", state.next_id);
            artifact.tenant_id = tenant_id;
            artifact.package_id = public_id;
            state.artifacts.push(artifact);
        }
        state.next_id = state.next_id.saturating_add(1);
        let skill_id = state.next_id;
        state.skills.push(SkillRecord {
            id: skill_id,
            uuid: format!("in-memory-public-skill-{skill_id}"),
            tenant_id,
            organization_id: 0,
            skill_key: clone.skill_key.clone(),
            package_key: clone.package_key.clone(),
            package_id: public_id,
            name: clone.display_name.clone(),
            summary: clone.summary.clone(),
            description: clone.description.clone(),
            market_status: "published".to_string(),
            visibility: SkillVisibility::Public,
            review_status: "approved".to_string(),
            categories: clone.categories.clone(),
            enabled: true,
            featured: false,
            install_count: 0,
            tags: clone.tags.clone(),
            allowed_role_codes: clone.allowed_role_codes.clone(),
            version: 1,
            created_at: timestamp.clone(),
            updated_at: timestamp,
            deleted_at: None,
        });
        state.packages.push(clone);
        let published = PublicMarketPublicationRecord {
            source_id: package_id,
            source_key: source.package_key,
            public_id,
        };
        state.public_market_publications.insert(
            (tenant_id, organization_id, package_id),
            published.clone(),
        );
        Ok(published)
    }

    async fn unpublish_public_skill_package(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_id: u64,
    ) -> SkillsResult<()> {
        let mut state = self.state.lock().expect("in-memory skills store poisoned");
        let source_exists = state.packages.iter().any(|package| {
            package.tenant_id == tenant_id
                && package.organization_id == organization_id
                && package.id == package_id
                && package.deleted_at.is_none()
        });
        if !source_exists {
            return Err(SkillsServiceError::NotFound(format!(
                "skill package {package_id}"
            )));
        }
        let Some(published) = state
            .public_market_publications
            .remove(&(tenant_id, organization_id, package_id))
        else {
            return Err(SkillsServiceError::NotFound(format!(
                "skill package {package_id} is not published to the public market"
            )));
        };
        let public_id = published.public_id;
        state.packages.retain(|package| {
            !(package.tenant_id == tenant_id
                && package.organization_id == 0
                && package.id == public_id
                && package.deleted_at.is_none())
        });
        state.artifacts.retain(|artifact| {
            !(artifact.tenant_id == tenant_id && artifact.package_id == public_id)
        });
        state.skills.retain(|skill| {
            !(skill.tenant_id == tenant_id
                && skill.organization_id == 0
                && skill.package_id == public_id)
        });
        Ok(())
    }

    async fn list_public_skill_publications(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> SkillsResult<Vec<PublicMarketPublicationRecord>> {
        let state = self.state.lock().expect("in-memory skills store poisoned");
        let mut items: Vec<PublicMarketPublicationRecord> = state
            .packages
            .iter()
            .filter(|package| {
                package.tenant_id == tenant_id
                    && package.organization_id == organization_id
                    && package.deleted_at.is_none()
                    && state
                        .public_market_publications
                        .contains_key(&(tenant_id, organization_id, package.id))
            })
            .filter_map(|package| {
                state
                    .public_market_publications
                    .get(&(tenant_id, organization_id, package.id))
                    .cloned()
            })
            .collect();
        items.sort_by(|left, right| {
            left.source_key
                .cmp(&right.source_key)
                .then_with(|| left.source_id.cmp(&right.source_id))
        });
        Ok(items)
    }

    async fn get_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> SkillsResult<VisibilityPolicyRecord> {
        let state = self.state.lock().expect("in-memory skills store poisoned");
        Ok(state
            .visibility_policies
            .get(&(tenant_id, organization_id))
            .cloned()
            .unwrap_or(VisibilityPolicyRecord {
                role_restriction_enabled: false,
                version: 1,
                updated_at: String::new(),
                updated_by: 0,
            }))
    }

    async fn update_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
        role_restriction_enabled: bool,
        expected_version: u64,
        updated_by: u64,
    ) -> SkillsResult<VisibilityPolicyRecord> {
        let mut state = self.state.lock().expect("in-memory skills store poisoned");
        let record = match state
            .visibility_policies
            .get_mut(&(tenant_id, organization_id))
        {
            None if expected_version > 1 => {
                return Err(SkillsServiceError::Conflict(
                    "visibility policy was created concurrently".to_string(),
                ));
            }
            None => {
                let record = VisibilityPolicyRecord {
                    role_restriction_enabled,
                    version: 1,
                    updated_at: String::new(),
                    updated_by,
                };
                state
                    .visibility_policies
                    .insert((tenant_id, organization_id), record.clone());
                record
            }
            Some(record) if record.version != expected_version => {
                return Err(SkillsServiceError::Conflict(
                    "visibility policy version changed".to_string(),
                ));
            }
            Some(record) => {
                record.role_restriction_enabled = role_restriction_enabled;
                record.version += 1;
                record.updated_by = updated_by;
                record.clone()
            }
        };
        Ok(record)
    }

    async fn get_category(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _category_id: u64,
    ) -> SkillsResult<SkillCategoryRecord> {
        unsupported("get_category")
    }

    async fn list_public_categories_page(
        &self,
        _tenant_id: u64,
        _category_type: &str,
        _params: OffsetListPageParams,
        _keyword: Option<&str>,
        _visible_only: bool,
        _status: Option<i16>,
    ) -> SkillsResult<(Vec<SkillCategoryRecord>, i64)> {
        unsupported("list_public_categories_page")
    }

    async fn get_public_category(
        &self,
        _tenant_id: u64,
        _category_id: u64,
    ) -> SkillsResult<SkillCategoryRecord> {
        unsupported("get_public_category")
    }

    async fn list_public_featured_shelves(
        &self,
        tenant_id: u64,
        scope: &str,
    ) -> SkillsResult<Vec<FeaturedShelfAdminRecord>> {
        let state = self.state.lock().expect("in-memory skills store poisoned");
        Ok(state
            .featured_shelves
            .get(&(tenant_id, 0, scope.to_string()))
            .cloned()
            .unwrap_or_default())
    }

    async fn get_public_featured_shelf(
        &self,
        tenant_id: u64,
        scope: &str,
        shelf_code: &str,
    ) -> SkillsResult<FeaturedShelfAdminRecord> {
        let state = self.state.lock().expect("in-memory skills store poisoned");
        state
            .featured_shelves
            .get(&(tenant_id, 0, scope.to_string()))
            .and_then(|shelves| {
                shelves
                    .iter()
                    .find(|shelf| shelf.shelf.shelf_code == shelf_code)
                    .cloned()
            })
            .ok_or_else(|| {
                SkillsServiceError::NotFound(format!("public featured shelf {shelf_code}"))
            })
    }

    async fn get_organization_skill_package_by_key(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_key: &str,
    ) -> SkillsResult<Option<SkillPackageRecord>> {
        let state = self.state.lock().expect("in-memory skills store poisoned");
        Ok(state
            .packages
            .iter()
            .find(|package| {
                package.tenant_id == tenant_id
                    && package.organization_id == organization_id
                    && package.package_key == package_key
                    && package.deleted_at.is_none()
            })
            .cloned())
    }

    async fn get_public_skill_package_by_key(
        &self,
        tenant_id: u64,
        package_key: &str,
    ) -> SkillsResult<SkillPackageRecord> {
        let state = self.state.lock().expect("in-memory skills store poisoned");
        state
            .packages
            .iter()
            .filter(|package| {
                package.package_key == package_key
                    && package.deleted_at.is_none()
                    && package.status == sdkwork_skills_contract::SkillLifecycleStatus::Active
                    && ((package.tenant_id == tenant_id && package.organization_id == 0)
                        || (package.tenant_id == 0 && package.organization_id == 0))
            })
            .min_by_key(|package| if package.tenant_id == tenant_id { 0 } else { 1 })
            .cloned()
            .ok_or_else(|| {
                SkillsServiceError::NotFound(format!("public skill package {package_key}"))
            })
    }

    async fn list_featured_shelves(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> SkillsResult<Vec<FeaturedShelfRecord>> {
        Ok(self
            .list_featured_shelves_admin(tenant_id, organization_id, scope)
            .await?
            .into_iter()
            .map(|record| record.shelf)
            .collect())
    }

    async fn list_featured_shelves_admin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> SkillsResult<Vec<FeaturedShelfAdminRecord>> {
        let state = self.state.lock().expect("in-memory skills store poisoned");
        Ok(state
            .featured_shelves
            .get(&(tenant_id, organization_id, scope.to_string()))
            .cloned()
            .unwrap_or_default())
    }

    async fn upsert_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        command: &UpsertFeaturedShelfCommand,
    ) -> SkillsResult<FeaturedShelfAdminRecord> {
        let mut state = self.state.lock().expect("in-memory skills store poisoned");
        let key = (tenant_id, organization_id, command.scope.clone());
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
            organization_id,
            created_by: operator_id,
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
        organization_id: u64,
        scope: &str,
        shelf_code: &str,
    ) -> SkillsResult<()> {
        let mut state = self.state.lock().expect("in-memory skills store poisoned");
        if let Some(shelves) =
            state
                .featured_shelves
                .get_mut(&(tenant_id, organization_id, scope.to_string()))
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
        _organization_id: u64,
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
        _organization_id: u64,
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
        _organization_id: u64,
        _category_id: u64,
    ) -> SkillsResult<SkillCategoryRecord> {
        unsupported("delete_category")
    }

    async fn apply_category_order(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _orders: &[(u64, i32)],
    ) -> SkillsResult<()> {
        unsupported("apply_category_order")
    }

    async fn count_skills_in_category(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _category_id: u64,
    ) -> SkillsResult<i64> {
        unsupported("count_skills_in_category")
    }

    async fn list_capabilities_page(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _params: OffsetListPageParams,
        _keyword: Option<&str>,
    ) -> SkillsResult<(Vec<SkillCapabilityRecord>, i64)> {
        unsupported("list_capabilities_page")
    }

    async fn get_capability(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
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
        _organization_id: u64,
        _package_id: u64,
        _params: OffsetListPageParams,
    ) -> SkillsResult<(Vec<SkillArtifactRecord>, i64)> {
        unsupported("list_artifacts_page")
    }

    async fn get_artifact(
        &self,
        tenant_id: u64,
        organization_id: u64,
        package_id: u64,
        artifact_id: u64,
    ) -> SkillsResult<SkillArtifactRecord> {
        let state = self.state.lock().expect("in-memory skills store poisoned");
        let package_in_scope = state.packages.iter().any(|package| {
            package.tenant_id == tenant_id
                && package.organization_id == organization_id
                && package.id == package_id
                && package.deleted_at.is_none()
        });
        if !package_in_scope {
            return Err(SkillsServiceError::NotFound(format!(
                "skill artifact {artifact_id}"
            )));
        }
        state
            .artifacts
            .iter()
            .find(|artifact| {
                artifact.tenant_id == tenant_id
                    && artifact.package_id == package_id
                    && artifact.id == artifact_id
            })
            .cloned()
            .ok_or_else(|| SkillsServiceError::NotFound(format!("skill artifact {artifact_id}")))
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
        _tenant_id: u64,
        _organization_id: u64,
        _artifact: SkillArtifactRecord,
    ) -> SkillsResult<SkillArtifactRecord> {
        unsupported("create_artifact")
    }

    async fn update_artifact(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _artifact: SkillArtifactRecord,
    ) -> SkillsResult<SkillArtifactRecord> {
        unsupported("update_artifact")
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
