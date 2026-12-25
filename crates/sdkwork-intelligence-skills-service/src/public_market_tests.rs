use sdkwork_skills_contract::{
    SkillArtifactRecord, SkillArtifactSource, SkillArtifactStatus, SkillInvocationKind,
    SkillLifecycleStatus, SkillPackageRecord, SkillRecord, SkillVisibility,
};
use sdkwork_utils_rust::data_visibility::{VisibilityFilter, VisibilityPolicy, VisibilityViewer};
use sdkwork_utils_rust::{CatalogViewFilter, OffsetListPageParams};

use crate::in_memory::InMemorySkillsRepository;
use crate::{SkillsService, SkillsServiceError};

fn public_package(tenant_id: u64, organization_id: u64, id: u64) -> SkillPackageRecord {
    SkillPackageRecord {
        id,
        uuid: format!("package-{id}"),
        tenant_id,
        organization_id,
        owner_user_id: 900,
        skill_key: "skill.demo.lookup".to_string(),
        package_key: "demo-lookup".to_string(),
        code: "demo_lookup".to_string(),
        display_name: "Demo Lookup".to_string(),
        summary: Some("Looks things up".to_string()),
        description: None,
        categories: vec!["automation".to_string()],
        tags: vec!["demo".to_string()],
        allowed_role_codes: vec![],
        cover_ref: String::new(),
        screenshot_refs: vec![],
        status: SkillLifecycleStatus::Active,
        visibility: SkillVisibility::Public,
        featured: true,
        sort_weight: 5,
        version: 3,
        created_at: "2026-12-01T00:00:00Z".to_string(),
        updated_at: "2026-12-02T00:00:00Z".to_string(),
        deleted_at: None,
    }
}

fn artifact(
    tenant_id: u64,
    package_id: u64,
    id: u64,
    version_label: &str,
    status: SkillArtifactStatus,
) -> SkillArtifactRecord {
    SkillArtifactRecord {
        id,
        uuid: format!("artifact-{id}"),
        tenant_id,
        package_id,
        version_label: version_label.to_string(),
        source: SkillArtifactSource::Git {
            repository_url: "https://github.com/sdkwork/demo-lookup.git".to_string(),
            repository_path: ".".to_string(),
            git_ref: None,
        },
        invocation_kind: SkillInvocationKind::LocalWorkflow,
        entrypoint: "SKILL.md".to_string(),
        input_schema: serde_json::json!({}),
        output_schema: serde_json::json!({}),
        config_schema: serde_json::json!({}),
        default_config: serde_json::json!({}),
        security_profile_id: None,
        status,
        capability_keys: vec!["skills.lookup.read".to_string()],
        published_at: Some("2026-12-01T00:00:00Z".to_string()),
        yanked_at: None,
        created_at: "2026-12-01T00:00:00Z".to_string(),
    }
}

fn seeded_repository() -> InMemorySkillsRepository {
    let repository = InMemorySkillsRepository::new();
    repository.seed_package(public_package(7, 0, 101));
    repository.seed_artifact(artifact(
        7,
        101,
        201,
        "1.0.0",
        SkillArtifactStatus::Published,
    ));
    repository.seed_artifact(artifact(7, 101, 202, "0.9.0", SkillArtifactStatus::Yanked));
    repository
}

#[tokio::test]
async fn tenant_login_cannot_import_a_public_package() {
    let service = SkillsService::new(seeded_repository());

    let error = service
        .import_public_skill_package(7, 0, 55, 101)
        .await
        .expect_err("a TENANT login has no organization to own the clone");

    assert!(matches!(
        error,
        SkillsServiceError::OrganizationScopeRequired(_)
    ));
}

#[tokio::test]
async fn organization_login_imports_the_public_package_as_its_own_clone() {
    let service = SkillsService::new(seeded_repository());

    let created = service
        .import_public_skill_package(7, 42, 55, 101)
        .await
        .expect("the public package imports into the caller organization");

    assert_eq!(7, created.tenant_id);
    assert_eq!(42, created.organization_id);
    assert_eq!(55, created.owner_user_id);
    assert_ne!(101, created.id);
    assert_eq!("skill.demo.lookup", created.skill_key);
    assert_eq!(SkillLifecycleStatus::Active, created.status);
    assert_eq!(SkillVisibility::Organization, created.visibility);
    assert!(!created.featured);
    assert_eq!(0, created.sort_weight);
    assert_eq!(1, created.version);

    // The import is not idempotent: the organization now owns the keys, so a
    // second import conflicts instead of overwriting the existing package.
    let second = service
        .import_public_skill_package(7, 42, 55, 101)
        .await
        .expect_err("a second import into the same organization conflicts");
    assert!(matches!(second, SkillsServiceError::Conflict(_)));
}

#[tokio::test]
async fn only_the_verified_tenants_public_tier_can_be_imported() {
    let repository = InMemorySkillsRepository::new();
    // Another tenant's global row and an organization-owned row of the
    // caller's own tenant are both outside the public tiers.
    repository.seed_package(public_package(8, 0, 301));
    repository.seed_artifact(artifact(
        8,
        301,
        401,
        "1.0.0",
        SkillArtifactStatus::Published,
    ));
    repository.seed_package(public_package(7, 42, 302));
    repository.seed_artifact(artifact(
        7,
        302,
        402,
        "1.0.0",
        SkillArtifactStatus::Published,
    ));
    let service = SkillsService::new(repository);

    for package_id in [301, 302, 999] {
        let error = service
            .import_public_skill_package(7, 42, 55, package_id)
            .await
            .expect_err("non-public packages are invisible to the importer");
        assert!(
            matches!(error, SkillsServiceError::NotFound(_)),
            "package {package_id} must collapse to NotFound, got {error:?}"
        );
    }
}

#[tokio::test]
async fn a_disabled_public_package_cannot_be_imported() {
    let repository = InMemorySkillsRepository::new();
    let mut disabled = public_package(7, 0, 101);
    disabled.status = SkillLifecycleStatus::Disabled;
    repository.seed_package(disabled);
    repository.seed_artifact(artifact(
        7,
        101,
        201,
        "1.0.0",
        SkillArtifactStatus::Published,
    ));
    let service = SkillsService::new(repository);

    let error = service
        .import_public_skill_package(7, 42, 55, 101)
        .await
        .expect_err("only an active public package can be imported");
    assert!(matches!(error, SkillsServiceError::InvalidArgument(_)));
}

fn skill(tenant_id: u64, organization_id: u64, id: u64, name: &str) -> SkillRecord {
    SkillRecord {
        id,
        uuid: format!("skill-{id}"),
        tenant_id,
        organization_id,
        skill_key: format!("skill.demo.{name}"),
        package_id: id + 1000,
        name: name.to_string(),
        summary: Some(format!("{name} summary")),
        description: None,
        market_status: "published".to_string(),
        visibility: SkillVisibility::Public,
        review_status: "approved".to_string(),
        categories: vec!["automation".to_string()],
        enabled: true,
        featured: false,
        install_count: 0,
        tags: vec![],
        allowed_role_codes: vec![],
        version: 1,
        created_at: "2026-12-01T00:00:00Z".to_string(),
        updated_at: "2026-12-01T00:00:00Z".to_string(),
        deleted_at: None,
    }
}

#[tokio::test]
async fn public_listing_reads_only_the_public_tiers_of_the_verified_tenant() {
    let repository = InMemorySkillsRepository::new();
    repository.seed_skill(skill(7, 0, 11, "tenant-global"));
    repository.seed_skill(skill(0, 0, 12, "platform-global"));
    repository.seed_skill(skill(7, 42, 13, "own-organization"));
    repository.seed_skill(skill(8, 0, 14, "other-tenant"));
    let mut deleted = skill(7, 0, 15, "deleted");
    deleted.deleted_at = Some("2026-12-03T00:00:00Z".to_string());
    repository.seed_skill(deleted);
    let service = SkillsService::new(repository);

    let visibility =
        VisibilityFilter::new(&VisibilityPolicy::all_roles(), VisibilityViewer::default());
    let (items, total) = service
        .list_public_skills_page(
            7,
            55,
            OffsetListPageParams {
                page: 1,
                page_size: 20,
                offset: 0,
            },
            None,
            &CatalogViewFilter::default(),
            &visibility,
        )
        .await
        .expect("the public listing answers");

    assert_eq!(2, total);
    let ids: Vec<u64> = items.iter().map(|item| item.id).collect();
    assert!(ids.contains(&11), "tenant-global tier is listed: {ids:?}");
    assert!(ids.contains(&12), "platform-global tier is listed: {ids:?}");
    assert!(
        items.iter().all(|item| item.organization_id == 0),
        "no organization-owned row leaks into the public market"
    );
}
