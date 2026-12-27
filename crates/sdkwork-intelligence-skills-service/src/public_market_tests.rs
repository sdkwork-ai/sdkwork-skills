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

fn organization_source_repository() -> InMemorySkillsRepository {
    let repository = InMemorySkillsRepository::new();
    let mut package = public_package(7, 42, 501);
    package.visibility = SkillVisibility::Organization;
    package.featured = false;
    repository.seed_package(package);
    repository.seed_artifact(artifact(
        7,
        501,
        601,
        "1.0.0",
        SkillArtifactStatus::Published,
    ));
    repository.seed_artifact(artifact(
        7,
        501,
        602,
        "1.1.0",
        SkillArtifactStatus::Draft,
    ));
    repository.seed_artifact(artifact(
        7,
        501,
        603,
        "0.9.0",
        SkillArtifactStatus::Yanked,
    ));
    repository
}

fn list_params() -> OffsetListPageParams {
    OffsetListPageParams {
        page: 1,
        page_size: 20,
        offset: 0,
    }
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
        package_key: format!("demo-{name}"),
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
async fn tenant_login_cannot_publish_or_unpublish_public_market_packages() {
    let service = SkillsService::new(organization_source_repository());

    let publish = service
        .publish_public_skill_package(7, 0, 55, 501)
        .await
        .expect_err("a TENANT login cannot publish an organization package");
    assert!(matches!(publish, SkillsServiceError::OrganizationScopeRequired(_)));

    let unpublish = service
        .unpublish_public_skill_package(7, 0, 501)
        .await
        .expect_err("a TENANT login cannot unpublish a public-market package");
    assert!(matches!(unpublish, SkillsServiceError::OrganizationScopeRequired(_)));

    let list = service
        .list_public_skill_publications(7, 0)
        .await
        .expect_err("a TENANT login has no organization publication scope");
    assert!(matches!(list, SkillsServiceError::OrganizationScopeRequired(_)));

    let zero_id = service
        .publish_public_skill_package(7, 42, 55, 0)
        .await
        .expect_err("a zero package id is rejected");
    assert!(matches!(zero_id, SkillsServiceError::InvalidArgument(_)));
}

#[tokio::test]
async fn organization_login_publishes_source_package_to_tenant_global_market() {
    let service = SkillsService::new(organization_source_repository());

    let published = service
        .publish_public_skill_package(7, 42, 55, 501)
        .await
        .expect("the organization source publishes into the public market");
    assert_eq!(501, published.source_id);
    assert_eq!("demo-lookup", published.source_key);
    assert_ne!(501, published.public_id);

    let publications = service
        .list_public_skill_publications(7, 42)
        .await
        .expect("publications list answers");
    assert_eq!(vec![published.clone()], publications);

    let visibility =
        VisibilityFilter::new(&VisibilityPolicy::all_roles(), VisibilityViewer::default());
    let (items, total) = service
        .list_public_skills_page(
            7,
            55,
            list_params(),
            None,
            &CatalogViewFilter::default(),
            &visibility,
        )
        .await
        .expect("public market list answers");
    assert_eq!(1, total);
    assert_eq!(0, items[0].organization_id);
    assert_eq!(published.public_id, items[0].package_id);

    let second = service
        .publish_public_skill_package(7, 42, 55, 501)
        .await
        .expect_err("an already published package conflicts");
    assert!(matches!(second, SkillsServiceError::Conflict(_)));
}

#[tokio::test]
async fn public_publish_requires_active_source_published_artifact_and_unique_public_keys() {
    let repository = InMemorySkillsRepository::new();
    let mut draft = public_package(7, 42, 501);
    draft.status = SkillLifecycleStatus::Draft;
    repository.seed_package(draft);
    repository.seed_artifact(artifact(
        7,
        501,
        601,
        "1.0.0",
        SkillArtifactStatus::Published,
    ));
    let mut active_without_published = public_package(7, 42, 502);
    active_without_published.code = "demo_other".to_string();
    active_without_published.package_key = "demo-other".to_string();
    active_without_published.skill_key = "skill.demo.other".to_string();
    repository.seed_package(active_without_published);
    repository.seed_artifact(artifact(
        7,
        502,
        602,
        "1.0.0",
        SkillArtifactStatus::Draft,
    ));
    let mut conflicting_source = public_package(7, 42, 503);
    conflicting_source.code = "demo_conflict".to_string();
    conflicting_source.package_key = "demo-conflict".to_string();
    conflicting_source.skill_key = "skill.demo.conflict".to_string();
    repository.seed_package(conflicting_source);
    repository.seed_artifact(artifact(
        7,
        503,
        603,
        "1.0.0",
        SkillArtifactStatus::Published,
    ));
    let mut existing_public = public_package(7, 0, 701);
    existing_public.code = "demo_conflict".to_string();
    existing_public.package_key = "demo-conflict".to_string();
    existing_public.skill_key = "skill.demo.conflict".to_string();
    repository.seed_package(existing_public);
    let service = SkillsService::new(repository);

    let draft_error = service
        .publish_public_skill_package(7, 42, 55, 501)
        .await
        .expect_err("a draft source cannot be published");
    assert!(matches!(draft_error, SkillsServiceError::InvalidArgument(_)));

    let artifact_error = service
        .publish_public_skill_package(7, 42, 55, 502)
        .await
        .expect_err("an active source needs a published artifact");
    assert!(matches!(artifact_error, SkillsServiceError::InvalidArgument(_)));

    let conflict_error = service
        .publish_public_skill_package(7, 42, 55, 503)
        .await
        .expect_err("a tenant-global key collision conflicts");
    assert!(matches!(conflict_error, SkillsServiceError::Conflict(_)));
}

#[tokio::test]
async fn public_unpublish_removes_only_the_marked_clone_and_keeps_the_source() {
    let service = SkillsService::new(organization_source_repository());
    let published = service
        .publish_public_skill_package(7, 42, 55, 501)
        .await
        .expect("publish first");

    service
        .unpublish_public_skill_package(7, 42, 501)
        .await
        .expect("unpublish succeeds");

    assert!(service
        .list_public_skill_publications(7, 42)
        .await
        .expect("publications after unpublish")
        .is_empty());
    let visibility =
        VisibilityFilter::new(&VisibilityPolicy::all_roles(), VisibilityViewer::default());
    let (items, total) = service
        .list_public_skills_page(
            7,
            55,
            list_params(),
            None,
            &CatalogViewFilter::default(),
            &visibility,
        )
        .await
        .expect("public market list after unpublish");
    assert_eq!(0, total);
    assert!(items.iter().all(|item| item.package_id != published.public_id));

    let missing = service
        .unpublish_public_skill_package(7, 42, 501)
        .await
        .expect_err("unpublishing an unpublished package is not found");
    assert!(matches!(missing, SkillsServiceError::NotFound(_)));

    let republished = service
        .publish_public_skill_package(7, 42, 55, 501)
        .await
        .expect("the untouched source republishes");
    assert_ne!(published.public_id, republished.public_id);
}

#[tokio::test]
async fn publications_and_source_scope_are_exact_to_tenant_and_organization() {
    let repository = organization_source_repository();
    let mut other_org = public_package(7, 43, 502);
    other_org.code = "demo_other".to_string();
    other_org.package_key = "demo-other".to_string();
    other_org.skill_key = "skill.demo.other".to_string();
    repository.seed_package(other_org);
    repository.seed_artifact(artifact(
        7,
        502,
        604,
        "1.0.0",
        SkillArtifactStatus::Published,
    ));
    let service = SkillsService::new(repository);

    service
        .publish_public_skill_package(7, 42, 55, 501)
        .await
        .expect("organization 42 publishes");
    service
        .publish_public_skill_package(7, 43, 56, 502)
        .await
        .expect("organization 43 publishes");

    let org42 = service
        .list_public_skill_publications(7, 42)
        .await
        .expect("org 42 publications");
    assert_eq!(1, org42.len());
    assert_eq!(501, org42[0].source_id);

    let org43 = service
        .list_public_skill_publications(7, 43)
        .await
        .expect("org 43 publications");
    assert_eq!(1, org43.len());
    assert_eq!(502, org43[0].source_id);

    let tenant_scope = service
        .list_public_skill_publications(7, 0)
        .await
        .expect_err("a TENANT login has no organization publication scope");
    assert!(matches!(
        tenant_scope,
        SkillsServiceError::OrganizationScopeRequired(_)
    ));

    let cross_org = service
        .publish_public_skill_package(7, 42, 55, 502)
        .await
        .expect_err("another organization's package is not found");
    assert!(matches!(cross_org, SkillsServiceError::NotFound(_)));
    let other_tenant = service
        .publish_public_skill_package(8, 42, 55, 501)
        .await
        .expect_err("another tenant's package is not found");
    assert!(matches!(other_tenant, SkillsServiceError::NotFound(_)));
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
