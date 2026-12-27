use std::time::{SystemTime, UNIX_EPOCH};

use sdkwork_database_id::SnowflakeIdGenerator;
use sdkwork_intelligence_skills_service::{
    FeaturedShelfMemberCommand, SkillCategoryMoveDirection, SkillsService, SkillsServiceError,
    UpsertFeaturedShelfCommand,
};
use sdkwork_skills_contract::{
    SkillArtifactRecord, SkillArtifactSource, SkillArtifactStatus, SkillCapabilityRecord,
    SkillCapabilityRiskLevel, SkillCategoryRecord, SkillInstallationRecord,
    SkillInstallationSubjectKind, SkillInvocationKind, SkillLifecycleStatus, SkillPackageRecord,
    SkillPackageSummary, SkillVisibility,
};
use sdkwork_utils_rust::data_visibility::{VisibilityFilter, VisibilityPolicy, VisibilityViewer};
use sdkwork_utils_rust::{CatalogViewFilter, OffsetListPageParams};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

use crate::{refresh_catalog_card, SkillCatalogLoader, SqlxSkillsRepository};
use sdkwork_web_bootstrap::CatalogLoader;

const POSTGRES_BASELINE: &str =
    include_str!("../../../database/ddl/baseline/postgres/0001_skills_baseline.sql");
const POSTGRES_VISIBILITY_MIGRATION: &str =
    include_str!("../../../database/migrations/postgres/0005_skills_role_visibility_policy.up.sql");
const POSTGRES_FEATURED_MIGRATION: &str =
    include_str!("../../../database/migrations/postgres/0002_skills_featured_curation.up.sql");
const POSTGRES_CATALOG_READ_MIGRATION: &str =
    include_str!("../../../database/migrations/postgres/0010_skills_catalog_read_indexes.up.sql");
const POSTGRES_CATALOG_CARD_MIGRATION: &str =
    include_str!("../../../database/migrations/postgres/0011_skills_catalog_rank.up.sql");
const POSTGRES_CATALOG_CREATED_ORDER_MIGRATION: &str =
    include_str!("../../../database/migrations/postgres/0014_skills_catalog_created_order.up.sql");
const POSTGRES_TEST_URL_ENV: &str = "SDKWORK_SKILLS_POSTGRES_URL";

struct PostgresTestContext {
    service: SkillsService<SqlxSkillsRepository>,
    pool: PgPool,
    admin_pool: PgPool,
    schema: String,
}

impl PostgresTestContext {
    async fn from_env() -> Option<Self> {
        let database_url = match std::env::var(POSTGRES_TEST_URL_ENV) {
            Ok(value) if !value.trim().is_empty() => value,
            _ => {
                eprintln!(
                    "skip Skills PostgreSQL repository contract: {POSTGRES_TEST_URL_ENV} is not set"
                );
                return None;
            }
        };
        let admin_pool = PgPoolOptions::new()
            .max_connections(1)
            .connect(&database_url)
            .await
            .expect("connect Skills PostgreSQL test database");
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time after Unix epoch")
            .as_nanos();
        let schema = format!("skills_test_{}_{}", std::process::id(), nonce);
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
            .execute(&admin_pool)
            .await
            .expect("create isolated Skills PostgreSQL test schema");

        let connection_schema = schema.clone();
        let pool = PgPoolOptions::new()
            .max_connections(4)
            .after_connect(move |connection, _metadata| {
                let statement = format!("SET search_path TO \"{connection_schema}\"");
                Box::pin(async move {
                    sqlx::query(sqlx::AssertSqlSafe(statement))
                        .execute(connection)
                        .await?;
                    Ok(())
                })
            })
            .connect(&database_url)
            .await
            .expect("connect isolated Skills PostgreSQL test pool");
        sqlx::raw_sql(POSTGRES_BASELINE)
            .execute(&pool)
            .await
            .expect("apply Skills PostgreSQL baseline");
        // The consolidated baseline already folds in the legacy migrations.
        // Replaying it after the post-GA migrations have dropped obsolete
        // columns trips their stale indexes; each fresh test schema needs one
        // clean baseline apply.
        sqlx::raw_sql(POSTGRES_VISIBILITY_MIGRATION)
            .execute(&pool)
            .await
            .expect("apply Skills role visibility migration");
        sqlx::raw_sql(POSTGRES_FEATURED_MIGRATION)
            .execute(&pool)
            .await
            .expect("apply Skills featured curation migration");
        sqlx::raw_sql(POSTGRES_CATALOG_READ_MIGRATION)
            .execute(&pool)
            .await
            .expect("apply Skills catalog read migration");
        sqlx::raw_sql(POSTGRES_CATALOG_CARD_MIGRATION)
            .execute(&pool)
            .await
            .expect("apply Skills catalog card migration");
        sqlx::raw_sql(POSTGRES_CATALOG_CREATED_ORDER_MIGRATION)
            .execute(&pool)
            .await
            .expect("apply Skills catalog created-order migration");

        let generator = SnowflakeIdGenerator::new(731).expect("create test Snowflake generator");
        let service = SkillsService::new(SqlxSkillsRepository::new(pool.clone(), generator));
        Some(Self {
            service,
            pool,
            admin_pool,
            schema,
        })
    }

    async fn cleanup(self) {
        let Self {
            service,
            pool,
            admin_pool,
            schema,
        } = self;
        drop(service);
        pool.close().await;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP SCHEMA \"{schema}\" CASCADE"
        )))
        .execute(&admin_pool)
        .await
        .expect("drop isolated Skills PostgreSQL test schema");
        admin_pool.close().await;
    }
}

fn all_roles_visibility() -> VisibilityFilter {
    VisibilityFilter::new(&VisibilityPolicy::all_roles(), VisibilityViewer::default())
}

fn role_restricted_visibility(roles: &[&str]) -> VisibilityFilter {
    VisibilityFilter::new(
        &VisibilityPolicy::role_restricted(),
        VisibilityViewer::new(roles.iter().map(|role| (*role).to_string())),
    )
}

fn page(page: i64, page_size: i64) -> OffsetListPageParams {
    OffsetListPageParams {
        page,
        page_size,
        offset: (page - 1) * page_size,
    }
}

fn category(tenant_id: u64) -> SkillCategoryRecord {
    SkillCategoryRecord {
        id: 0,
        uuid: String::new(),
        tenant_id,
        organization_id: 0,
        category_type: "skill_market".to_string(),
        code: "coding".to_string(),
        name: "Coding".to_string(),
        description: Some("Coding automation skills".to_string()),
        parent_id: None,
        sort_weight: 10,
        icon_ref: None,
        tags: Vec::new(),
        attributes: std::collections::BTreeMap::new(),
        permission_code: "skills.market.read".to_string(),
        visible: true,
        status: 1,
        version: 0,
        created_at: String::new(),
        updated_at: String::new(),
    }
}

fn capability(tenant_id: u64) -> SkillCapabilityRecord {
    SkillCapabilityRecord {
        id: 0,
        uuid: String::new(),
        tenant_id,
        organization_id: 0,
        capability_key: "project.read".to_string(),
        display_name: "Project Read".to_string(),
        description: Some("Read authorized project content".to_string()),
        risk_level: SkillCapabilityRiskLevel::Sensitive,
        status: 1,
        version: 0,
        created_at: String::new(),
        updated_at: String::new(),
    }
}

fn artifact(tenant_id: u64, package_id: u64, version_label: &str) -> SkillArtifactRecord {
    SkillArtifactRecord {
        id: 0,
        uuid: String::new(),
        tenant_id,
        package_id,
        version_label: version_label.to_string(),
        source: SkillArtifactSource::DriveFile {
            drive_uri: format!("drive://spaces/skills/nodes/artifact-{version_label}"),
            checksum_sha256: "a".repeat(64),
            size_bytes: Some(4096),
        },
        invocation_kind: SkillInvocationKind::LocalWorkflow,
        entrypoint: "workflows/main.yaml".to_string(),
        input_schema: serde_json::json!({}),
        output_schema: serde_json::json!({}),
        config_schema: serde_json::json!({}),
        default_config: serde_json::json!({}),
        security_profile_id: Some("skills.standard".to_string()),
        status: SkillArtifactStatus::Published,
        capability_keys: vec!["project.read".to_string()],
        published_at: None,
        yanked_at: None,
        created_at: String::new(),
    }
}

fn package(tenant_id: u64, suffix: &str) -> SkillPackageRecord {
    SkillPackageRecord {
        id: 0,
        uuid: String::new(),
        tenant_id,
        organization_id: 17,
        owner_user_id: 23,
        skill_key: format!("skill.{suffix}"),
        package_key: format!("com.sdkwork.skills.{suffix}"),
        code: suffix.to_string(),
        display_name: format!("{suffix} skill"),
        summary: Some("Production skill".to_string()),
        description: Some("A normalized Skills marketplace package".to_string()),
        categories: vec!["coding".to_string()],
        tags: vec!["automation".to_string(), "coding".to_string()],
        allowed_role_codes: Vec::new(),
        cover_ref: format!("drive://spaces/skills/nodes/{suffix}-cover"),
        screenshot_refs: vec![format!("drive://spaces/skills/nodes/{suffix}-shot-1")],
        status: SkillLifecycleStatus::Active,
        visibility: SkillVisibility::Public,
        featured: true,
        sort_weight: 100,
        version: 0,
        created_at: String::new(),
        updated_at: String::new(),
        deleted_at: None,
    }
}

fn installation(
    tenant_id: u64,
    package_id: u64,
    artifact_id: u64,
    subject_kind: SkillInstallationSubjectKind,
    subject_id: u64,
) -> SkillInstallationRecord {
    SkillInstallationRecord {
        id: 0,
        uuid: String::new(),
        tenant_id,
        organization_id: 17,
        subject_kind,
        subject_id,
        skill_id: 0,
        package_id,
        artifact_id,
        installed_by_user_id: 23,
        install_status: "installed".to_string(),
        enabled: true,
        config: serde_json::json!({"mode": "safe"}),
        version: 0,
        installed_at: String::new(),
        updated_at: String::new(),
    }
}

async fn verify_marketplace_and_subject_installations(
    service: &SkillsService<SqlxSkillsRepository>,
) {
    let tenant_id = 7;
    let category = service
        .create_category(category(tenant_id))
        .await
        .expect("create category");
    assert_ne!(category.id, 0);

    let capability = service
        .create_capability(capability(tenant_id))
        .await
        .expect("create capability");
    assert_eq!(capability.version, 1);

    let first = service
        .create_skill_package(
            package(tenant_id, "code-review"),
            artifact(tenant_id, 0, "1.0.0"),
        )
        .await
        .expect("create first package aggregate");
    let second = service
        .create_skill_package(
            package(tenant_id, "test-authoring"),
            artifact(tenant_id, 0, "1.0.0"),
        )
        .await
        .expect("create second package aggregate");
    assert_ne!(first.id, second.id);
    assert_eq!(first.categories, vec!["coding"]);
    assert_eq!(
        first.cover_ref,
        "drive://spaces/skills/nodes/code-review-cover"
    );
    assert_eq!(
        first.screenshot_refs,
        vec!["drive://spaces/skills/nodes/code-review-shot-1"]
    );

    let (packages, package_total) = service
        .list_skill_packages_page(
            tenant_id,
            17,
            page(1, 1),
            None,
            &CatalogViewFilter::all_data(),
            None,
        )
        .await
        .expect("list package page");
    assert_eq!(packages.len(), 1);
    assert_eq!(package_total, 2);

    let (skills, skill_total) = service
        .list_hub_skills_page(
            tenant_id,
            17,
            23,
            page(1, 10),
            Some("skill"),
            &CatalogViewFilter::all_data(),
            &all_roles_visibility(),
        )
        .await
        .expect("list marketplace skills");
    assert_eq!(skills.len(), 2);
    assert_eq!(skill_total, 2);

    let (artifacts, artifact_total) = service
        .list_artifacts_page(tenant_id, 17, first.id, page(1, 10))
        .await
        .expect("list immutable artifacts");
    assert_eq!(artifact_total, 1);
    assert_eq!(artifacts[0].capability_keys, vec!["project.read"]);
    let artifact_id = artifacts[0].id;

    for (kind, subject_id) in [
        (SkillInstallationSubjectKind::User, 23),
        (SkillInstallationSubjectKind::Organization, 17),
        (SkillInstallationSubjectKind::Project, 59),
        (SkillInstallationSubjectKind::Agent, 61),
    ] {
        let installed = service
            .install_skill(installation(
                tenant_id,
                first.id,
                artifact_id,
                kind,
                subject_id,
            ))
            .await
            .expect("install exact published artifact");
        assert_eq!(installed.subject_kind, kind);
        assert_eq!(installed.artifact_id, artifact_id);

        let (items, total) = service
            .list_installations_page(tenant_id, 17, kind.as_str(), subject_id, page(1, 10))
            .await
            .expect("list subject installation");
        assert_eq!(total, 1);
        assert_eq!(items, vec![installed]);
    }

    let reinstalled = service
        .install_skill(installation(
            tenant_id,
            first.id,
            artifact_id,
            SkillInstallationSubjectKind::User,
            23,
        ))
        .await
        .expect("idempotently update existing subject installation");
    assert_eq!(reinstalled.version, 2);

    let skill = service
        .get_skill(
            tenant_id,
            17,
            23,
            "skill.code-review",
            &all_roles_visibility(),
        )
        .await
        .expect("retrieve marketplace skill");
    assert_eq!(skill.install_count, 4);

    let duplicate = service
        .create_artifact(tenant_id, 17, artifact(tenant_id, first.id, "1.0.0"))
        .await
        .expect_err("artifact versions are immutable and unique per package");
    assert!(matches!(duplicate, SkillsServiceError::Conflict(_)));

    let wrong_tenant = service
        .get_skill_package(tenant_id + 1, 17, first.id)
        .await
        .expect_err("tenant isolation must hide another tenant package");
    assert!(matches!(wrong_tenant, SkillsServiceError::NotFound(_)));
}

async fn verify_optimistic_updates_and_soft_delete(service: &SkillsService<SqlxSkillsRepository>) {
    let tenant_id = 11;
    service
        .create_category(category(tenant_id))
        .await
        .expect("create category");
    let original = service
        .create_capability(capability(tenant_id))
        .await
        .expect("create capability");

    let mut first_update = original.clone();
    first_update.display_name = "Project Read Access".to_string();
    let updated = service
        .update_capability(first_update)
        .await
        .expect("update current capability version");
    assert_eq!(updated.version, original.version + 1);

    let mut stale_update = original;
    stale_update.display_name = "Stale Update".to_string();
    let conflict = service
        .update_capability(stale_update)
        .await
        .expect_err("reject stale capability update");
    assert!(matches!(conflict, SkillsServiceError::Conflict(_)));

    let package = service
        .create_skill_package(
            package(tenant_id, "cleanup"),
            artifact(tenant_id, 0, "1.0.0"),
        )
        .await
        .expect("create package");
    let (artifacts, _) = service
        .list_artifacts_page(tenant_id, 17, package.id, page(1, 10))
        .await
        .expect("list package artifact");
    service
        .install_skill(installation(
            tenant_id,
            package.id,
            artifacts[0].id,
            SkillInstallationSubjectKind::Agent,
            73,
        ))
        .await
        .expect("install before package deletion");

    service
        .delete_skill_package(tenant_id, 17, package.id)
        .await
        .expect("soft delete package aggregate");
    let deleted = service
        .get_skill_package(tenant_id, 17, package.id)
        .await
        .expect_err("soft-deleted package is not retrievable");
    assert!(matches!(deleted, SkillsServiceError::NotFound(_)));
    let (installations, total) = service
        .list_installations_page(
            tenant_id,
            17,
            SkillInstallationSubjectKind::Agent.as_str(),
            73,
            page(1, 10),
        )
        .await
        .expect("list installations after aggregate deletion");
    assert!(installations.is_empty());
    assert_eq!(total, 0);
}

async fn verify_installable_artifact_visibility(service: &SkillsService<SqlxSkillsRepository>) {
    let tenant_id = 13;
    service
        .create_category(category(tenant_id))
        .await
        .expect("create category");
    service
        .create_capability(capability(tenant_id))
        .await
        .expect("create capability");

    let mut private_package = package(tenant_id, "private-review");
    private_package.visibility = SkillVisibility::Private;
    let created = service
        .create_skill_package(private_package, artifact(tenant_id, 0, "1.0.0"))
        .await
        .expect("create private active package");

    let mut draft = artifact(tenant_id, created.id, "1.1.0");
    draft.status = SkillArtifactStatus::Draft;
    service
        .create_artifact(tenant_id, 17, draft)
        .await
        .expect("create unpublished artifact");

    let (hidden, hidden_total) = service
        .list_installable_artifacts_page(tenant_id, 17, 24, created.id, page(1, 10))
        .await
        .expect("hide private package from another user");
    assert!(hidden.is_empty());
    assert_eq!(hidden_total, 0);

    let (visible, visible_total) = service
        .list_installable_artifacts_page(tenant_id, 17, 23, created.id, page(1, 10))
        .await
        .expect("list published artifact for package owner");
    assert_eq!(visible_total, 1);
    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].status, SkillArtifactStatus::Published);

    let mut organization_package = created;
    organization_package.visibility = SkillVisibility::Organization;
    let organization_package = service
        .update_skill_package(organization_package)
        .await
        .expect("publish package to its organization");
    let (_, same_organization_total) = service
        .list_installable_artifacts_page(tenant_id, 17, 24, organization_package.id, page(1, 10))
        .await
        .expect("list artifact for same organization");
    assert_eq!(same_organization_total, 1);
    let (_, other_organization_total) = service
        .list_installable_artifacts_page(tenant_id, 18, 24, organization_package.id, page(1, 10))
        .await
        .expect("hide artifact from another organization");
    assert_eq!(other_organization_total, 0);

    let mut disabled_package = organization_package;
    disabled_package.status = SkillLifecycleStatus::Disabled;
    let disabled_package = service
        .update_skill_package(disabled_package)
        .await
        .expect("disable package");
    let (_, disabled_total) = service
        .list_installable_artifacts_page(tenant_id, 17, 23, disabled_package.id, page(1, 10))
        .await
        .expect("hide artifacts from disabled package");
    assert_eq!(disabled_total, 0);
}

async fn verify_database_integrity(service: &SkillsService<SqlxSkillsRepository>, pool: &PgPool) {
    let tenant_id = 19;
    service
        .create_category(category(tenant_id))
        .await
        .expect("create category");
    service
        .create_capability(capability(tenant_id))
        .await
        .expect("create capability");
    let first = service
        .create_skill_package(
            package(tenant_id, "integrity-first"),
            artifact(tenant_id, 0, "1.0.0"),
        )
        .await
        .expect("create first package");
    let second = service
        .create_skill_package(
            package(tenant_id, "integrity-second"),
            artifact(tenant_id, 0, "1.0.0"),
        )
        .await
        .expect("create second package");
    let first_artifact_id = service
        .list_artifacts_page(tenant_id, 17, first.id, page(1, 10))
        .await
        .expect("list first package artifacts")
        .0[0]
        .id;
    let second_artifact_id = service
        .list_artifacts_page(tenant_id, 17, second.id, page(1, 10))
        .await
        .expect("list second package artifacts")
        .0[0]
        .id;
    let first_skill_id = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM skills_definition WHERE tenant_id=$1 AND package_id=$2",
    )
    .bind(tenant_id as i64)
    .bind(first.id as i64)
    .fetch_one(pool)
    .await
    .expect("resolve first skill id");

    let multi_owner = sqlx::query(
        "INSERT INTO skills_asset (
             id, uuid, tenant_id, skill_id, package_id, asset_type, purpose, media_resource_id
         ) VALUES (91, 'multi-owner', $1, $2, $3, 'image', 'icon', 'media-91')",
    )
    .bind(tenant_id as i64)
    .bind(first_skill_id)
    .bind(first.id as i64)
    .execute(pool)
    .await;
    assert!(multi_owner.is_err(), "an asset must have exactly one owner");

    let invalid_lifecycle = sqlx::query("UPDATE skills_artifact SET status='draft' WHERE id=$1")
        .bind(first_artifact_id as i64)
        .execute(pool)
        .await;
    assert!(
        invalid_lifecycle.is_err(),
        "artifact status and lifecycle timestamps must remain consistent"
    );

    let installed = service
        .install_skill(installation(
            tenant_id,
            first.id,
            first_artifact_id,
            SkillInstallationSubjectKind::User,
            23,
        ))
        .await
        .expect("install first package artifact");
    let cross_package_artifact =
        sqlx::query("UPDATE skills_installation SET artifact_id=$1 WHERE id=$2")
            .bind(second_artifact_id as i64)
            .bind(installed.id as i64)
            .execute(pool)
            .await;
    assert!(
        cross_package_artifact.is_err(),
        "an installation artifact must belong to its package"
    );

    let has_redundant_skill_id: bool = sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM information_schema.columns
            WHERE table_schema=current_schema()
              AND table_name='skills_installation'
              AND column_name='skill_id'
        )",
    )
    .fetch_one(pool)
    .await
    .expect("inspect installation columns");
    assert!(!has_redundant_skill_id);
}

async fn verify_concurrent_installation(
    service: &SkillsService<SqlxSkillsRepository>,
    pool: &PgPool,
) {
    let tenant_id = 23;
    service
        .create_category(category(tenant_id))
        .await
        .expect("create category");
    service
        .create_capability(capability(tenant_id))
        .await
        .expect("create capability");
    let created = service
        .create_skill_package(
            package(tenant_id, "concurrent-install"),
            artifact(tenant_id, 0, "1.0.0"),
        )
        .await
        .expect("create package");
    let artifact_id = service
        .list_artifacts_page(tenant_id, 17, created.id, page(1, 10))
        .await
        .expect("list package artifacts")
        .0[0]
        .id;
    let first_service = service.clone();
    let second_service = service.clone();
    let first_record = installation(
        tenant_id,
        created.id,
        artifact_id,
        SkillInstallationSubjectKind::Organization,
        17,
    );
    let second_record = first_record.clone();

    let (first_result, second_result) = tokio::join!(
        first_service.install_skill(first_record),
        second_service.install_skill(second_record)
    );
    let first_installation = first_result.expect("first concurrent installation succeeds");
    let second_installation = second_result.expect("second concurrent installation succeeds");
    assert_eq!(first_installation.id, second_installation.id);

    let installation_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM skills_installation
         WHERE tenant_id=$1 AND organization_id=17 AND subject_kind='organization'
           AND subject_id=17 AND package_id=$2 AND deleted_at IS NULL",
    )
    .bind(tenant_id as i64)
    .bind(created.id as i64)
    .fetch_one(pool)
    .await
    .expect("count active installations");
    assert_eq!(installation_count, 1);

    let install_count = sqlx::query_scalar::<_, i64>(
        "SELECT install_count FROM skills_definition WHERE tenant_id=$1 AND package_id=$2",
    )
    .bind(tenant_id as i64)
    .bind(created.id as i64)
    .fetch_one(pool)
    .await
    .expect("read aggregate install count");
    assert_eq!(install_count, 1);
}

fn catalog_category(tenant_id: u64, code: &str, visible: bool, status: i16) -> SkillCategoryRecord {
    SkillCategoryRecord {
        code: code.to_string(),
        name: code.to_string(),
        visible,
        status,
        ..category(tenant_id)
    }
}

async fn verify_catalog_view_filters(service: &SkillsService<SqlxSkillsRepository>) {
    let tenant_id = 29;
    let organization_id = 17;
    let user_id = 23;

    for (code, visible, status) in [
        ("coding", true, 1),
        ("writing", true, 1),
        ("archived-category", false, 1),
        ("disabled-category", true, 0),
    ] {
        service
            .create_category(catalog_category(tenant_id, code, visible, status))
            .await
            .expect("create catalog category");
    }
    service
        .create_capability(capability(tenant_id))
        .await
        .expect("create catalog capability");

    let mut coding_package = package(tenant_id, "catalog-coding");
    coding_package.categories = vec!["coding".to_string()];
    service
        .create_skill_package(coding_package, artifact(tenant_id, 0, "1.0.0"))
        .await
        .expect("create coding package");

    let mut writing_package = package(tenant_id, "catalog-writing");
    writing_package.categories = vec!["writing".to_string()];
    service
        .create_skill_package(writing_package, artifact(tenant_id, 0, "1.0.0"))
        .await
        .expect("create writing package");

    let mut finance_package = package(tenant_id, "catalog-finance");
    finance_package.categories = vec!["coding".to_string()];
    finance_package.allowed_role_codes = vec!["org_finance".to_string()];
    service
        .create_skill_package(finance_package, artifact(tenant_id, 0, "1.0.0"))
        .await
        .expect("create role restricted package");

    let all_data = CatalogViewFilter::all_data();
    let (_, all_total) = service
        .list_skill_packages_page(tenant_id, organization_id, page(1, 10), None, &all_data, None)
        .await
        .expect("list every package");
    assert_eq!(all_total, 3);

    let coding_only = CatalogViewFilter::from_query(Some("coding"), None);
    let (coding_packages, coding_total) = service
        .list_skill_packages_page(tenant_id, organization_id, page(1, 10), None, &coding_only, None)
        .await
        .expect("list coding packages");
    assert_eq!(coding_total, 2);
    assert!(coding_packages
        .iter()
        .all(|item| item.categories == vec!["coding".to_string()]));

    let (_, coding_upper_total) = service
        .list_skill_packages_page(
            tenant_id,
            organization_id,
            page(1, 10),
            None,
            &CatalogViewFilter::from_query(Some("CODING"), None),
            None,
        )
        .await
        .expect("list coding packages with a case-insensitive selector");
    assert_eq!(coding_upper_total, 2);

    let operations_scope = CatalogViewFilter::from_query(None, Some("org_operations"));
    let (operations_packages, operations_total) = service
        .list_skill_packages_page(tenant_id, organization_id, page(1, 10), None, &operations_scope, None)
        .await
        .expect("list packages inside the operations role scope");
    assert_eq!(operations_total, 2);
    assert!(operations_packages
        .iter()
        .all(|item| item.allowed_role_codes.is_empty()));

    let (_, finance_total) = service
        .list_skill_packages_page(
            tenant_id,
            organization_id,
            page(1, 10),
            None,
            &CatalogViewFilter::from_query(None, Some("ORG_FINANCE")),
            None,
        )
        .await
        .expect("list packages inside the finance role scope");
    assert_eq!(finance_total, 3);

    let combined = CatalogViewFilter::from_query(Some("coding"), Some("org_operations"));
    let (combined_packages, combined_total) = service
        .list_skill_packages_page(tenant_id, organization_id, page(1, 10), None, &combined, None)
        .await
        .expect("compose the category and role filters");
    assert_eq!(combined_total, 1);
    assert_eq!(combined_packages[0].code, "catalog-coding");

    let (marketplace_packages, marketplace_total) = service
        .list_marketplace_skill_packages_page(
            tenant_id,
            organization_id,
            user_id,
            page(1, 10),
            None,
            &coding_only,
            &all_roles_visibility(),
        )
        .await
        .expect("list marketplace coding packages");
    assert_eq!(marketplace_total, 2);
    assert!(marketplace_packages
        .iter()
        .all(|item| item.categories.contains(&"coding".to_string())));

    let (writing_skills, writing_total) = service
        .list_hub_skills_page(
            tenant_id,
            organization_id,
            user_id,
            page(1, 10),
            None,
            &CatalogViewFilter::from_query(Some("writing"), None),
            &all_roles_visibility(),
        )
        .await
        .expect("list writing skills");
    assert_eq!(writing_total, 1);
    assert_eq!(writing_skills[0].skill_key, "skill.catalog-writing");

    let (operations_skills, operations_skill_total) = service
        .list_hub_skills_page(
            tenant_id,
            organization_id,
            user_id,
            page(1, 10),
            None,
            &CatalogViewFilter::all_data(),
            &role_restricted_visibility(&["org_operations"]),
        )
        .await
        .expect("list skills inside the operations role scope");
    assert_eq!(operations_skill_total, 2);
    assert!(operations_skills
        .iter()
        .all(|item| item.allowed_role_codes.is_empty()));

    let (visible_categories, visible_total) = service
        .list_categories_page(tenant_id, 0, "skill_market", page(1, 10), None, true, None)
        .await
        .expect("list visible catalog categories");
    assert_eq!(visible_total, 2);
    assert!(visible_categories
        .iter()
        .all(|item| item.visible && item.status == 1));

    let (admin_categories, admin_total) = service
        .list_categories_page(tenant_id, 0, "skill_market", page(1, 10), None, false, None)
        .await
        .expect("list every catalog category for the admin surface");
    assert_eq!(admin_total, 4);
    assert_eq!(admin_categories.len(), 4);
}

#[allow(clippy::too_many_arguments)]
async fn create_summary_package(
    service: &SkillsService<SqlxSkillsRepository>,
    tenant_id: u64,
    suffix: &str,
    organization_id: u64,
    status: SkillLifecycleStatus,
    featured: bool,
    categories: &[&str],
    allowed_role_codes: &[&str],
) -> SkillPackageRecord {
    let mut record = package(tenant_id, suffix);
    record.organization_id = organization_id;
    record.status = status;
    record.featured = featured;
    record.categories = categories.iter().map(|code| code.to_string()).collect();
    record.allowed_role_codes = allowed_role_codes
        .iter()
        .map(|code| code.to_string())
        .collect();
    service
        .create_skill_package(record, artifact(tenant_id, 0, "1.0.0"))
        .await
        .expect("create summary fixture package")
}

/// Package summary counts cover every matching row in the resolved scope under
/// the same keyword, category, role and lifecycle filters as the list, and
/// `total` equals the list total rather than the size of one page.
async fn verify_package_summary_aggregates_filters_and_scope(
    service: &SkillsService<SqlxSkillsRepository>,
) {
    let tenant_id = 61;
    let organization_id = 17;
    let other_tenant_id = 62;
    let other_organization_id = 18;

    for code in ["coding", "writing"] {
        service
            .create_category(catalog_category(tenant_id, code, true, 1))
            .await
            .expect("create summary catalog category");
    }
    service
        .create_capability(capability(tenant_id))
        .await
        .expect("create summary catalog capability");
    service
        .create_capability(capability(other_tenant_id))
        .await
        .expect("create other tenant summary catalog capability");

    create_summary_package(
        service,
        tenant_id,
        "summary-alpha",
        organization_id,
        SkillLifecycleStatus::Active,
        true,
        &["coding"],
        &[],
    )
    .await;
    create_summary_package(
        service,
        tenant_id,
        "summary-beta",
        organization_id,
        SkillLifecycleStatus::Active,
        false,
        &["coding"],
        &["org_finance"],
    )
    .await;
    create_summary_package(
        service,
        tenant_id,
        "summary-gamma",
        organization_id,
        SkillLifecycleStatus::Disabled,
        true,
        &["writing"],
        &["org_legal"],
    )
    .await;
    create_summary_package(
        service,
        tenant_id,
        "summary-delta",
        organization_id,
        SkillLifecycleStatus::Draft,
        false,
        &["coding"],
        &[],
    )
    .await;
    create_summary_package(
        service,
        tenant_id,
        "summary-epsilon",
        organization_id,
        SkillLifecycleStatus::Archived,
        true,
        &["coding"],
        &[],
    )
    .await;
    let soft_deleted = create_summary_package(
        service,
        tenant_id,
        "summary-zeta",
        organization_id,
        SkillLifecycleStatus::Active,
        true,
        &["coding"],
        &[],
    )
    .await;
    service
        .delete_skill_package(tenant_id, organization_id, soft_deleted.id)
        .await
        .expect("soft-delete the summary fixture package");

    create_summary_package(
        service,
        tenant_id,
        "summary-global",
        0,
        SkillLifecycleStatus::Active,
        true,
        &["coding"],
        &[],
    )
    .await;
    create_summary_package(
        service,
        tenant_id,
        "summary-other-org",
        other_organization_id,
        SkillLifecycleStatus::Active,
        true,
        &["coding"],
        &[],
    )
    .await;
    create_summary_package(
        service,
        other_tenant_id,
        "summary-other-tenant",
        organization_id,
        SkillLifecycleStatus::Active,
        true,
        &[],
        &[],
    )
    .await;

    let all_data = CatalogViewFilter::all_data();

    let summary = service
        .summarize_skill_packages(tenant_id, organization_id, None, &all_data, None)
        .await
        .expect("summarize the whole resolved scope");
    assert_eq!(
        summary,
        SkillPackageSummary {
            total: 5,
            active: 2,
            disabled: 1,
            featured: 3,
        }
    );

    let (first_page, list_total) = service
        .list_skill_packages_page(
            tenant_id,
            organization_id,
            page(1, 2),
            None,
            &all_data,
            None,
        )
        .await
        .expect("read the first package page");
    assert_eq!(first_page.len(), 2);
    assert_eq!(list_total, summary.total);
    assert_eq!(list_total, 5);

    let keyword_summary = service
        .summarize_skill_packages(tenant_id, organization_id, Some("alpha"), &all_data, None)
        .await
        .expect("summarize the keyword match");
    assert_eq!(
        keyword_summary,
        SkillPackageSummary {
            total: 1,
            active: 1,
            disabled: 0,
            featured: 1,
        }
    );

    let writing = CatalogViewFilter::from_query(Some("writing"), None);
    let category_summary = service
        .summarize_skill_packages(tenant_id, organization_id, None, &writing, None)
        .await
        .expect("summarize the category match");
    assert_eq!(
        category_summary,
        SkillPackageSummary {
            total: 1,
            active: 0,
            disabled: 1,
            featured: 1,
        }
    );
    let (_, category_total) = service
        .list_skill_packages_page(
            tenant_id,
            organization_id,
            page(1, 10),
            None,
            &writing,
            None,
        )
        .await
        .expect("list the category match");
    assert_eq!(category_total, category_summary.total);

    let finance = CatalogViewFilter::from_query(None, Some("org_finance"));
    let finance_summary = service
        .summarize_skill_packages(tenant_id, organization_id, None, &finance, None)
        .await
        .expect("summarize the finance role scope");
    assert_eq!(
        finance_summary,
        SkillPackageSummary {
            total: 4,
            active: 2,
            disabled: 0,
            featured: 2,
        }
    );
    let (_, finance_total) = service
        .list_skill_packages_page(
            tenant_id,
            organization_id,
            page(1, 10),
            None,
            &finance,
            None,
        )
        .await
        .expect("list the finance role scope");
    assert_eq!(finance_total, finance_summary.total);

    let legal = CatalogViewFilter::from_query(None, Some("org_legal"));
    let legal_summary = service
        .summarize_skill_packages(tenant_id, organization_id, None, &legal, None)
        .await
        .expect("summarize the legal role scope");
    assert_eq!(
        legal_summary,
        SkillPackageSummary {
            total: 4,
            active: 1,
            disabled: 1,
            featured: 3,
        }
    );

    let active_summary = service
        .summarize_skill_packages(
            tenant_id,
            organization_id,
            None,
            &all_data,
            Some(SkillLifecycleStatus::Active),
        )
        .await
        .expect("summarize the active lifecycle");
    assert_eq!(
        active_summary,
        SkillPackageSummary {
            total: 2,
            active: 2,
            disabled: 0,
            featured: 1,
        }
    );

    let combined_summary = service
        .summarize_skill_packages(
            tenant_id,
            organization_id,
            Some("summary"),
            &CatalogViewFilter::from_query(Some("coding"), Some("org_finance")),
            Some(SkillLifecycleStatus::Active),
        )
        .await
        .expect("summarize the combined filters");
    assert_eq!(
        combined_summary,
        SkillPackageSummary {
            total: 2,
            active: 2,
            disabled: 0,
            featured: 1,
        }
    );
    let (_, combined_total) = service
        .list_skill_packages_page(
            tenant_id,
            organization_id,
            page(1, 10),
            Some("summary"),
            &CatalogViewFilter::from_query(Some("coding"), Some("org_finance")),
            Some(SkillLifecycleStatus::Active),
        )
        .await
        .expect("list the combined filters");
    assert_eq!(combined_total, combined_summary.total);

    let global_summary = service
        .summarize_skill_packages(tenant_id, 0, None, &all_data, None)
        .await
        .expect("summarize the tenant-global organization bucket");
    assert_eq!(
        global_summary,
        SkillPackageSummary {
            total: 1,
            active: 1,
            disabled: 0,
            featured: 1,
        }
    );
    let (_, global_total) = service
        .list_skill_packages_page(tenant_id, 0, page(1, 10), None, &all_data, None)
        .await
        .expect("list the tenant-global organization bucket");
    assert_eq!(global_total, global_summary.total);

    let other_org_summary = service
        .summarize_skill_packages(tenant_id, other_organization_id, None, &all_data, None)
        .await
        .expect("summarize the other organization");
    assert_eq!(
        other_org_summary,
        SkillPackageSummary {
            total: 1,
            active: 1,
            disabled: 0,
            featured: 1,
        }
    );
    let other_tenant_summary = service
        .summarize_skill_packages(other_tenant_id, organization_id, None, &all_data, None)
        .await
        .expect("summarize the other tenant");
    assert_eq!(
        other_tenant_summary,
        SkillPackageSummary {
            total: 1,
            active: 1,
            disabled: 0,
            featured: 1,
        }
    );
    let empty_summary = service
        .summarize_skill_packages(other_tenant_id, 0, None, &all_data, None)
        .await
        .expect("summarize an empty tenant-global bucket");
    assert_eq!(empty_summary, SkillPackageSummary::default());
}

async fn verify_installation_lifecycle(service: &SkillsService<SqlxSkillsRepository>) {
    let tenant_id = 31;
    service
        .create_category(category(tenant_id))
        .await
        .expect("create lifecycle category");
    service
        .create_capability(capability(tenant_id))
        .await
        .expect("create lifecycle capability");
    let created = service
        .create_skill_package(
            package(tenant_id, "installation-lifecycle"),
            artifact(tenant_id, 0, "1.0.0"),
        )
        .await
        .expect("create lifecycle package");
    let artifact_id = service
        .list_artifacts_page(tenant_id, 17, created.id, page(1, 10))
        .await
        .expect("list lifecycle artifacts")
        .0[0]
        .id;
    let installed = service
        .install_skill(installation(
            tenant_id,
            created.id,
            artifact_id,
            SkillInstallationSubjectKind::User,
            23,
        ))
        .await
        .expect("install lifecycle skill");

    let mut disabled = installed.clone();
    disabled.install_status = "disabled".to_string();
    disabled.enabled = false;
    let disabled = service
        .update_installation(disabled)
        .await
        .expect("disable installed skill");
    assert_eq!(2, disabled.version);
    assert!(!disabled.enabled);

    let mut stale = disabled.clone();
    stale.install_status = "installed".to_string();
    stale.enabled = true;
    stale.version = 1;
    let conflict = service
        .update_installation(stale)
        .await
        .expect_err("stale lifecycle update must conflict");
    assert!(matches!(conflict, SkillsServiceError::Conflict(_)));

    let mut inconsistent = disabled.clone();
    inconsistent.install_status = "installed".to_string();
    let invalid = service
        .update_installation(inconsistent)
        .await
        .expect_err("installed status requires enabled=true");
    assert!(matches!(invalid, SkillsServiceError::InvalidArgument(_)));

    let mut removed = disabled;
    removed.install_status = "removed".to_string();
    removed.enabled = false;
    let removed = service
        .update_installation(removed)
        .await
        .expect("remove installed skill");
    assert_eq!(3, removed.version);
    let missing = service
        .get_installation(tenant_id, 17, "user", 23, removed.id)
        .await
        .expect_err("removed installation is not active");
    assert!(matches!(missing, SkillsServiceError::NotFound(_)));

    let reinstalled = service
        .install_skill(installation(
            tenant_id,
            created.id,
            artifact_id,
            SkillInstallationSubjectKind::User,
            23,
        ))
        .await
        .expect("reinstall removed skill into a fresh active row");
    assert_ne!(removed.id, reinstalled.id);
    assert_eq!(1, reinstalled.version);
    let wrong_scope = service
        .get_installation(tenant_id, 17, "user", 24, reinstalled.id)
        .await
        .expect_err("installation reads are subject scoped");
    assert!(matches!(wrong_scope, SkillsServiceError::NotFound(_)));
}

fn featured_member(
    item_key: &str,
    sort_order: i32,
    display_name: Option<&str>,
) -> FeaturedShelfMemberCommand {
    FeaturedShelfMemberCommand {
        item_key: item_key.to_string(),
        sort_order,
        install_with_collection: true,
        display_name: display_name.map(str::to_string),
        display_description: None,
    }
}

fn featured_command(
    kind: &str,
    members: Vec<FeaturedShelfMemberCommand>,
) -> UpsertFeaturedShelfCommand {
    UpsertFeaturedShelfCommand {
        scope: "skill".to_string(),
        shelf_code: "editor-picks".to_string(),
        kind: kind.to_string(),
        title: "Editor picks".to_string(),
        description: Some("Curated by the operator".to_string()),
        title_locales: serde_json::json!({ "zh-CN": "编辑精选" }),
        description_locales: serde_json::json!({ "zh-CN": "运营精选" }),
        artwork_url: Some("https://cdn.example.test/editor-picks.png".to_string()),
        sort_order: 10,
        visibility: Some("organization".to_string()),
        allowed_role_codes: vec![
            "org_operations".to_string(),
            " Org_Admin ".to_string(),
            "org_admin".to_string(),
        ],
        members,
    }
}

/// Curation is a replace-the-set write: the stored shelf and its member order
/// survive a repeated PUT, and a delete takes the members with the shelf.
async fn verify_featured_curation(service: &SkillsService<SqlxSkillsRepository>) {
    let tenant_id = 41;
    let stored = service
        .upsert_featured_shelf(
            tenant_id,
            0,
            7,
            &featured_command(
                "collection",
                vec![
                    featured_member("gamma", 30, Some("Gamma on this shelf")),
                    featured_member("alpha", 10, Some("Alpha on this shelf")),
                    featured_member("beta", 20, None),
                ],
            ),
        )
        .await
        .expect("store a curated collection");
    assert_eq!(stored.shelf.scope, "skill");
    assert_eq!(stored.shelf.kind, "collection");
    assert_eq!(stored.visibility, "organization");
    assert_eq!(stored.organization_id, 0);
    assert_eq!(stored.created_by, 7);
    assert_eq!(
        stored.allowed_role_codes,
        ["org_admin".to_string(), "org_operations".to_string()]
    );
    assert_eq!(
        stored
            .shelf
            .items
            .iter()
            .map(|item| item.item_key.as_str())
            .collect::<Vec<_>>(),
        ["alpha", "beta", "gamma"]
    );
    assert_eq!(
        stored.shelf.items[0].display_name.as_deref(),
        Some("Alpha on this shelf")
    );

    // The same shelf_code replaces the whole member set and keeps its identity.
    let replaced = service
        .upsert_featured_shelf(
            tenant_id,
            0,
            7,
            &featured_command(
                "collection",
                vec![
                    featured_member("beta", 10, None),
                    featured_member("delta", 20, Some("Delta")),
                ],
            ),
        )
        .await
        .expect("replace the curated collection");
    assert_eq!(stored.shelf.id, replaced.shelf.id);
    assert_eq!(stored.shelf.uuid, replaced.shelf.uuid);

    let admin = service
        .list_featured_shelves_admin(tenant_id, 0, "skill")
        .await
        .expect("read the admin projection");
    assert_eq!(1, admin.len(), "a repeated put never duplicates a shelf");
    assert_eq!(admin[0].visibility, "organization");
    assert_eq!(
        admin[0]
            .shelf
            .items
            .iter()
            .map(|item| item.item_key.as_str())
            .collect::<Vec<_>>(),
        ["beta", "delta"]
    );

    let consumer = service
        .list_featured_shelves(tenant_id, 0, "skill")
        .await
        .expect("read the consumer projection");
    assert_eq!(1, consumer.len());
    assert!(service
        .list_featured_shelves(tenant_id + 1, 0, "skill")
        .await
        .expect("another tenant reads its own scope")
        .is_empty());

    // A featured member key resolves through the same audience and role
    // predicate as the marketplace package read.
    service
        .create_category(category(tenant_id))
        .await
        .expect("create the shared coding category");
    service
        .create_capability(capability(tenant_id))
        .await
        .expect("create the shared project capability");
    let mut restricted_package = package(tenant_id, "featured-restricted");
    restricted_package.allowed_role_codes = vec!["org_finance".to_string()];
    service
        .create_skill_package(
            restricted_package,
            artifact(tenant_id, 0, "featured-restricted-1.0.0"),
        )
        .await
        .expect("create a role-restricted package");
    let restricted_key = "com.sdkwork.skills.featured-restricted";
    assert!(service
        .catalog_skill_package_visible(tenant_id, 17, 23, restricted_key, &all_roles_visibility())
        .await
        .expect("read with policy off"));
    assert!(!service
        .catalog_skill_package_visible(
            tenant_id,
            17,
            23,
            restricted_key,
            &role_restricted_visibility(&[]),
        )
        .await
        .expect("read with no roles"));
    assert!(service
        .catalog_skill_package_visible(
            tenant_id,
            17,
            23,
            restricted_key,
            &role_restricted_visibility(&["org_finance"]),
        )
        .await
        .expect("read with the granted role"));

    // An item shelf must hold exactly one member.
    let item_without_member = service
        .upsert_featured_shelf(tenant_id, 0, 7, &featured_command("item", Vec::new()))
        .await;
    assert!(matches!(
        item_without_member,
        Err(SkillsServiceError::InvalidArgument(_))
    ));

    service
        .delete_featured_shelf(tenant_id, 0, "skill", "editor-picks")
        .await
        .expect("delete the curated shelf");
    assert!(service
        .list_featured_shelves_admin(tenant_id, 0, "skill")
        .await
        .expect("read the shelves after delete")
        .is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn postgres_enforces_skills_repository_contracts() {
    let Some(context) = PostgresTestContext::from_env().await else {
        return;
    };

    verify_marketplace_and_subject_installations(&context.service).await;
    verify_optimistic_updates_and_soft_delete(&context.service).await;
    verify_installable_artifact_visibility(&context.service).await;
    verify_database_integrity(&context.service, &context.pool).await;
    verify_concurrent_installation(&context.service, &context.pool).await;
    verify_catalog_view_filters(&context.service).await;
    verify_installation_lifecycle(&context.service).await;
    verify_featured_curation(&context.service).await;

    context.cleanup().await;
}

/// A state row holds the unfiltered tenant catalog size. Filtered requests must
/// not read it, or `total_pages`/`has_more` would paginate past the real end.
async fn verify_catalog_state_total_scope(
    service: &SkillsService<SqlxSkillsRepository>,
    pool: &PgPool,
) {
    let tenant_id = 47;
    service
        .create_category(category(tenant_id))
        .await
        .expect("create the coding category");
    let mut writing = category(tenant_id);
    writing.code = "writing".to_string();
    writing.name = "Writing".to_string();
    service
        .create_category(writing)
        .await
        .expect("create the writing category");
    service
        .create_capability(capability(tenant_id))
        .await
        .expect("create the catalog capability");

    service
        .create_skill_package(
            package(tenant_id, "alpha-state"),
            artifact(tenant_id, 0, "1.0.0"),
        )
        .await
        .expect("create the coding package");
    let mut writing_package = package(tenant_id, "beta-state");
    writing_package.categories = vec!["writing".to_string()];
    service
        .create_skill_package(writing_package, artifact(tenant_id, 0, "1.0.0"))
        .await
        .expect("create the writing package");

    sqlx::query("UPDATE skills_catalog_read_state SET item_count = $2 WHERE tenant_id = $1")
        .bind(tenant_id as i64)
        .bind(4242_i64)
        .execute(pool)
        .await
        .expect("seed the tenant catalog count");

    let (all_items, all_total) = service
        .list_hub_skills_page(
            tenant_id,
            17,
            23,
            page(1, 10),
            None,
            &CatalogViewFilter::all_data(),
            &all_roles_visibility(),
        )
        .await
        .expect("list the unfiltered catalog");
    assert_eq!(all_items.len(), 2);
    assert_eq!(
        all_total, 4242,
        "the unfiltered listing must read the maintained state count"
    );

    let (keyword_items, keyword_total) = service
        .list_hub_skills_page(
            tenant_id,
            17,
            23,
            page(1, 10),
            Some("alpha"),
            &CatalogViewFilter::all_data(),
            &all_roles_visibility(),
        )
        .await
        .expect("list the keyword-filtered catalog");
    assert_eq!(keyword_items.len(), 1);
    assert_eq!(
        keyword_total, 1,
        "a keyword listing must return the exact filtered count"
    );

    let (category_items, category_total) = service
        .list_hub_skills_page(
            tenant_id,
            17,
            23,
            page(1, 10),
            None,
            &CatalogViewFilter::from_query(Some("writing"), None),
            &all_roles_visibility(),
        )
        .await
        .expect("list the category-filtered catalog");
    assert_eq!(category_items.len(), 1);
    assert_eq!(
        category_total, 1,
        "a category listing must return the exact filtered count"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn postgres_catalog_state_total_scope() {
    let Some(context) = PostgresTestContext::from_env().await else {
        return;
    };

    verify_catalog_state_total_scope(&context.service, &context.pool).await;

    context.cleanup().await;
}

/// The materialized card serves an unfiltered page after refresh; before the
/// refresh (empty view) the listing falls back to the live statement.
async fn verify_catalog_card_read_model(
    service: &SkillsService<SqlxSkillsRepository>,
    pool: &PgPool,
) {
    let tenant_id = 53;
    service
        .create_category(category(tenant_id))
        .await
        .expect("create the coding category");
    let mut writing = category(tenant_id);
    writing.code = "writing".to_string();
    writing.name = "Writing".to_string();
    service
        .create_category(writing)
        .await
        .expect("create the writing category");
    service
        .create_capability(capability(tenant_id))
        .await
        .expect("create the catalog capability");

    service
        .create_skill_package(
            package(tenant_id, "alpha-card"),
            artifact(tenant_id, 0, "1.0.0"),
        )
        .await
        .expect("create the coding package");
    let mut writing_package = package(tenant_id, "beta-card");
    writing_package.categories = vec!["writing".to_string()];
    service
        .create_skill_package(writing_package, artifact(tenant_id, 0, "1.0.0"))
        .await
        .expect("create the writing package");

    // The view has not been refreshed yet, so the unfiltered page must come
    // from the live statement and still return every row.
    let (before_items, before_total) = service
        .list_hub_skills_page(
            tenant_id,
            17,
            23,
            page(1, 10),
            None,
            &CatalogViewFilter::all_data(),
            &all_roles_visibility(),
        )
        .await
        .expect("list before the view refresh");
    assert_eq!(before_items.len(), 2);
    assert_eq!(before_total, 2);

    let (_elapsed_ms, rows) = refresh_catalog_card(pool)
        .await
        .expect("refresh the materialized catalog card");
    assert_eq!(rows, 2, "the refreshed view holds this schema's catalog");

    let (page_items, page_total) = service
        .list_hub_skills_page(
            tenant_id,
            17,
            23,
            page(1, 10),
            None,
            &CatalogViewFilter::all_data(),
            &all_roles_visibility(),
        )
        .await
        .expect("list from the materialized view");
    assert_eq!(page_items.len(), 2);
    assert_eq!(page_total, 2);

    let (deep_items, deep_total) = service
        .list_hub_skills_page(
            tenant_id,
            17,
            23,
            page(101, 48),
            None,
            &CatalogViewFilter::all_data(),
            &all_roles_visibility(),
        )
        .await
        .expect("list a deep page from the materialized view");
    assert!(deep_items.is_empty());
    assert_eq!(deep_total, 2);

    let (keyword_items, keyword_total) = service
        .list_hub_skills_page(
            tenant_id,
            17,
            23,
            page(1, 10),
            Some("alpha"),
            &CatalogViewFilter::all_data(),
            &all_roles_visibility(),
        )
        .await
        .expect("list a keyword page");
    assert_eq!(keyword_items.len(), 1);
    assert_eq!(keyword_total, 1);

    let (category_items, category_total) = service
        .list_hub_skills_page(
            tenant_id,
            17,
            23,
            page(1, 10),
            None,
            &CatalogViewFilter::from_query(Some("writing"), None),
            &all_roles_visibility(),
        )
        .await
        .expect("list a category page");
    assert_eq!(category_items.len(), 1);
    assert_eq!(category_total, 1);
}

async fn verify_disabled_package_catalog_visibility(
    service: &SkillsService<SqlxSkillsRepository>,
    pool: &PgPool,
) {
    let tenant_id = 59;
    service
        .create_category(category(tenant_id))
        .await
        .expect("create the coding category");
    service
        .create_capability(capability(tenant_id))
        .await
        .expect("create the catalog capability");
    let created = service
        .create_skill_package(
            package(tenant_id, "disable-me"),
            artifact(tenant_id, 0, "1.0.0"),
        )
        .await
        .expect("create the package");
    let mut other = package(tenant_id, "keep-enabled");
    other.featured = false;
    service
        .create_skill_package(other, artifact(tenant_id, 0, "1.0.0"))
        .await
        .expect("create the comparison package");
    service
        .upsert_featured_shelf(
            tenant_id,
            0,
            23,
            &featured_command(
                "collection",
                vec![featured_member(
                    &created.package_key,
                    10,
                    Some("Disable me"),
                )],
            ),
        )
        .await
        .expect("feature the package");

    refresh_catalog_card(pool)
        .await
        .expect("populate the materialized catalog");
    let mut disabled = created.clone();
    disabled.status = SkillLifecycleStatus::Disabled;
    let disabled = service
        .update_skill_package(disabled)
        .await
        .expect("disable the package");

    let (items, total) = service
        .list_hub_skills_page(
            tenant_id,
            17,
            23,
            page(1, 10),
            None,
            &CatalogViewFilter::all_data(),
            &all_roles_visibility(),
        )
        .await
        .expect("list the live catalog after disabling");
    assert_eq!(total, 1);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].skill_key, "skill.keep-enabled");

    let detail = service
        .get_skill(
            tenant_id,
            17,
            23,
            &created.skill_key,
            &all_roles_visibility(),
        )
        .await;
    assert!(matches!(detail, Err(SkillsServiceError::NotFound(_))));

    let shelves = service
        .list_featured_shelves(tenant_id, 0, "skill")
        .await
        .expect("list public featured shelves");
    assert!(
        shelves[0].items.is_empty(),
        "the disabled package must not remain in the storefront shelf"
    );
    let admin_shelves = service
        .list_featured_shelves_admin(tenant_id, 0, "skill")
        .await
        .expect("list admin featured shelves");
    assert_eq!(
        admin_shelves[0].shelf.items.len(),
        1,
        "admin curation keeps the disabled member for later re-enablement"
    );

    refresh_catalog_card(pool)
        .await
        .expect("rebuild the catalog after disabling");
    let (items, total) = service
        .list_hub_skills_page(
            tenant_id,
            17,
            23,
            page(1, 10),
            None,
            &CatalogViewFilter::all_data(),
            &all_roles_visibility(),
        )
        .await
        .expect("list from the rebuilt catalog");
    assert_eq!(total, 1);
    assert_eq!(items.len(), 1);

    let mut enabled = disabled;
    enabled.status = SkillLifecycleStatus::Active;
    service
        .update_skill_package(enabled)
        .await
        .expect("re-enable the package");
    let (items, total) = service
        .list_hub_skills_page(
            tenant_id,
            17,
            23,
            page(1, 10),
            None,
            &CatalogViewFilter::all_data(),
            &all_roles_visibility(),
        )
        .await
        .expect("list immediately after re-enabling");
    assert_eq!(total, 2);
    assert_eq!(items.len(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn postgres_disabled_package_is_hidden_from_storefront() {
    let Some(context) = PostgresTestContext::from_env().await else {
        return;
    };

    verify_disabled_package_catalog_visibility(&context.service, &context.pool).await;

    context.cleanup().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn postgres_catalog_card_read_model() {
    let Some(context) = PostgresTestContext::from_env().await else {
        return;
    };

    verify_catalog_card_read_model(&context.service, &context.pool).await;

    context.cleanup().await;
}

/// The process snapshot loader reads the same rank-ordered card rows the page
/// returns, and reports the read-state generation once that row exists.
async fn verify_catalog_snapshot_loader(
    service: &SkillsService<SqlxSkillsRepository>,
    pool: &PgPool,
) {
    let tenant_id = 61;
    service
        .create_category(category(tenant_id))
        .await
        .expect("create the coding category");
    service
        .create_capability(capability(tenant_id))
        .await
        .expect("create the catalog capability");
    service
        .create_skill_package(
            package(tenant_id, "alpha-snapshot"),
            artifact(tenant_id, 0, "1.0.0"),
        )
        .await
        .expect("create the alpha package");
    service
        .create_skill_package(
            package(tenant_id, "beta-snapshot"),
            artifact(tenant_id, 0, "1.0.0"),
        )
        .await
        .expect("create the beta package");
    refresh_catalog_card(pool)
        .await
        .expect("refresh the materialized catalog card");

    sqlx::query("DELETE FROM skills_catalog_read_state WHERE tenant_id = $1")
        .bind(tenant_id as i64)
        .execute(pool)
        .await
        .expect("simulate a tenant without a read-state row");

    let loader = SkillCatalogLoader::new(pool.clone(), tenant_id);
    // No read-state row yet: the loader reports "no generation" and fills.
    assert_eq!(loader.probe().await.expect("probe"), None);
    let (generation, snapshot) = loader.fill().await.expect("fill");
    assert_eq!(generation, 0);
    assert!(
        snapshot.card_usable,
        "the refreshed view is entirely visible to the unfiltered page"
    );
    assert_eq!(snapshot.rows.len(), 2);
    assert_eq!(snapshot.total_items, 2);

    let rank_order: Vec<String> = sqlx::query_scalar(
        "SELECT skill_key FROM skill_catalog_card WHERE tenant_id = $1 ORDER BY catalog_rank",
    )
    .bind(tenant_id as i64)
    .fetch_all(pool)
    .await
    .expect("read the rank order");
    let snapshot_order: Vec<String> = snapshot
        .rows
        .iter()
        .map(|row| row.skill_key.clone())
        .collect();
    assert_eq!(
        snapshot_order, rank_order,
        "the snapshot keeps the page's catalog_rank order"
    );

    sqlx::query("UPDATE skills_catalog_read_state SET item_count = $2 WHERE tenant_id = $1")
        .bind(tenant_id as i64)
        .bind(4_242_i64)
        .execute(pool)
        .await
        .expect("seed the tenant catalog count");
    assert_eq!(
        loader.probe().await.expect("probe"),
        Some(1),
        "the state revision is the generation the refresher probes"
    );
    let (generation, snapshot) = loader.fill().await.expect("refill");
    assert_eq!(generation, 1);
    assert_eq!(
        snapshot.total_items, 4_242,
        "the page total stays the maintained state count"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn postgres_catalog_snapshot_loader() {
    let database_url = match std::env::var(POSTGRES_TEST_URL_ENV) {
        Ok(value) if !value.trim().is_empty() => value,
        _ => {
            eprintln!(
                "skip Skills catalog snapshot loader contract: {POSTGRES_TEST_URL_ENV} is not set"
            );
            return;
        }
    };
    let admin_pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(&database_url)
        .await
        .expect("connect Skills PostgreSQL test database");
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time after Unix epoch")
        .as_nanos();
    let schema = format!("skills_snapshot_{}_{}", std::process::id(), nonce);
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin_pool)
        .await
        .expect("create isolated Skills snapshot schema");
    // `pg_trgm` is installed once per database, possibly by an earlier test
    // schema you cannot drop from here. Keep that schema on the search path so
    // `gin_trgm_ops` resolves even though the baseline does not re-create it.
    let trigram_schema: Option<String> = sqlx::query_scalar(
        "SELECT n.nspname FROM pg_extension e
         JOIN pg_namespace n ON n.oid = e.extnamespace
         WHERE e.extname = 'pg_trgm'",
    )
    .fetch_optional(&admin_pool)
    .await
    .expect("read the pg_trgm schema");
    let connection_schema = match trigram_schema {
        Some(trigram) if trigram != schema => format!("\"{schema}\", \"{trigram}\""),
        _ => format!("\"{schema}\""),
    };
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .after_connect(move |connection, _metadata| {
            let statement = format!("SET search_path TO {connection_schema}");
            Box::pin(async move {
                sqlx::query(sqlx::AssertSqlSafe(statement))
                    .execute(connection)
                    .await?;
                Ok(())
            })
        })
        .connect(&database_url)
        .await
        .expect("connect isolated Skills snapshot pool");
    // Applied once: the shared context re-applies the baseline to prove
    // idempotence, and that reapply currently trips on a column an earlier
    // folded statement still indexes. The loader needs one clean schema.
    sqlx::raw_sql(POSTGRES_BASELINE)
        .execute(&pool)
        .await
        .expect("apply Skills PostgreSQL baseline once");

    let generator = SnowflakeIdGenerator::new(736).expect("create snapshot Snowflake generator");
    let service = SkillsService::new(SqlxSkillsRepository::new(pool.clone(), generator));
    verify_catalog_snapshot_loader(&service, &pool).await;

    drop(service);
    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA \"{schema}\" CASCADE"
    )))
    .execute(&admin_pool)
    .await
    .expect("drop isolated Skills snapshot schema");
    admin_pool.close().await;
}

/// Every unconfigured admin list defaults to the newest row first, while the
/// marketplace and category surfaces keep their explicit curation order and
/// only use newest-first as the fallback tie-break.
async fn verify_default_list_orders(service: &SkillsService<SqlxSkillsRepository>, pool: &PgPool) {
    async fn set_created_at(pool: &PgPool, table: &str, id: u64, created_at: &str) {
        let sql = format!("UPDATE {table} SET created_at = $2::timestamptz WHERE id = $1");
        sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
            .bind(id as i64)
            .bind(created_at)
            .execute(pool)
            .await
            .expect("set the controlled created_at");
    }

    async fn set_package_times(
        pool: &PgPool,
        tenant_id: u64,
        package_id: u64,
        created_at: &str,
        updated_at: &str,
    ) {
        sqlx::query(
            "UPDATE skills_package
             SET created_at = $3::timestamptz, updated_at = $4::timestamptz
             WHERE tenant_id = $1 AND id = $2",
        )
        .bind(tenant_id as i64)
        .bind(package_id as i64)
        .bind(created_at)
        .bind(updated_at)
        .execute(pool)
        .await
        .expect("set the controlled package timestamps");
        sqlx::query(
            "UPDATE skills_definition
             SET created_at = $3::timestamptz, updated_at = $4::timestamptz
             WHERE tenant_id = $1 AND package_id = $2",
        )
        .bind(tenant_id as i64)
        .bind(package_id as i64)
        .bind(created_at)
        .bind(updated_at)
        .execute(pool)
        .await
        .expect("set the controlled skill definition timestamps");
    }

    let tenant_id = 91;
    let organization_id = 17;
    let user_id = 23;
    let all_data = CatalogViewFilter::all_data();
    let all_roles = all_roles_visibility();

    let mut coding_category = catalog_category(tenant_id, "coding", true, 1);
    coding_category.sort_weight = 50;
    let coding_category = service
        .create_category(coding_category)
        .await
        .expect("create the package taxonomy category");

    let mut newest_unconfigured = catalog_category(tenant_id, "zeta-zero-new", true, 1);
    newest_unconfigured.sort_weight = 0;
    let newest_unconfigured = service
        .create_category(newest_unconfigured)
        .await
        .expect("create the newest unconfigured category");
    let mut oldest_unconfigured = catalog_category(tenant_id, "alpha-zero-old", true, 1);
    oldest_unconfigured.sort_weight = 0;
    let oldest_unconfigured = service
        .create_category(oldest_unconfigured)
        .await
        .expect("create the oldest unconfigured category");
    let mut weight_five = catalog_category(tenant_id, "middle-weight-5", true, 1);
    weight_five.sort_weight = 5;
    let weight_five = service
        .create_category(weight_five)
        .await
        .expect("create the weight-5 category");
    let mut weight_ten = catalog_category(tenant_id, "beta-weight-10", true, 1);
    weight_ten.sort_weight = 10;
    let weight_ten = service
        .create_category(weight_ten)
        .await
        .expect("create the weight-10 category");

    for (id, created_at) in [
        (newest_unconfigured.id, "2026-03-03T00:00:00Z"),
        (oldest_unconfigured.id, "2026-03-01T00:00:00Z"),
        (weight_five.id, "2026-03-02T00:00:00Z"),
        (weight_ten.id, "2026-03-04T00:00:00Z"),
        (coding_category.id, "2026-03-05T00:00:00Z"),
    ] {
        set_created_at(pool, "skills_category", id, created_at).await;
    }

    let project_read = service
        .create_capability(capability(tenant_id))
        .await
        .expect("create the artifact capability");
    let mut newest_capability = capability(tenant_id);
    newest_capability.capability_key = "zeta.new".to_string();
    newest_capability.display_name = "Zeta new capability".to_string();
    let newest_capability = service
        .create_capability(newest_capability)
        .await
        .expect("create the newest capability");
    let mut oldest_capability = capability(tenant_id);
    oldest_capability.capability_key = "alpha.old".to_string();
    oldest_capability.display_name = "Alpha old capability".to_string();
    let oldest_capability = service
        .create_capability(oldest_capability)
        .await
        .expect("create the oldest capability");
    let mut middle_capability = capability(tenant_id);
    middle_capability.capability_key = "middle.mid".to_string();
    middle_capability.display_name = "Middle capability".to_string();
    let middle_capability = service
        .create_capability(middle_capability)
        .await
        .expect("create the middle capability");

    for (id, created_at) in [
        (newest_capability.id, "2026-02-03T00:00:00Z"),
        (middle_capability.id, "2026-02-02T00:00:00Z"),
        (oldest_capability.id, "2026-02-01T00:00:00Z"),
        (project_read.id, "2026-01-15T00:00:00Z"),
    ] {
        set_created_at(pool, "skills_capability", id, created_at).await;
    }

    let mut oldest_package = package(tenant_id, "order-old");
    oldest_package.featured = true;
    oldest_package.sort_weight = 900;
    let oldest_package = service
        .create_skill_package(oldest_package, artifact(tenant_id, 0, "1.0.0"))
        .await
        .expect("create the oldest curated package");
    let mut alpha_package = package(tenant_id, "order-alpha");
    alpha_package.featured = false;
    alpha_package.sort_weight = 0;
    let alpha_package = service
        .create_skill_package(alpha_package, artifact(tenant_id, 0, "1.0.0"))
        .await
        .expect("create the alpha unconfigured package");
    let mut beta_package = package(tenant_id, "order-beta");
    beta_package.featured = false;
    beta_package.sort_weight = 0;
    let beta_package = service
        .create_skill_package(beta_package, artifact(tenant_id, 0, "1.0.0"))
        .await
        .expect("create the beta unconfigured package");
    let mut middle_package = package(tenant_id, "order-mid");
    middle_package.featured = true;
    middle_package.sort_weight = 50;
    let middle_package = service
        .create_skill_package(middle_package, artifact(tenant_id, 0, "1.0.0"))
        .await
        .expect("create the middle curated package");
    assert!(
        beta_package.id > alpha_package.id,
        "the equal-timestamp packages need distinct descending ids"
    );

    for (package_id, created_at, updated_at) in [
        (
            oldest_package.id,
            "2026-01-01T00:00:00Z",
            "2026-01-01T00:00:00Z",
        ),
        (
            alpha_package.id,
            "2026-01-03T00:00:00Z",
            "2026-01-05T00:00:00Z",
        ),
        (
            beta_package.id,
            "2026-01-03T00:00:00Z",
            "2026-01-04T00:00:00Z",
        ),
        (
            middle_package.id,
            "2026-01-02T00:00:00Z",
            "2026-01-02T00:00:00Z",
        ),
    ] {
        set_package_times(pool, tenant_id, package_id, created_at, updated_at).await;
    }

    let (admin_first, admin_total) = service
        .list_skill_packages_page(
            tenant_id,
            organization_id,
            page(1, 2),
            None,
            &all_data,
            None,
        )
        .await
        .expect("list the first admin package page");
    assert_eq!(admin_total, 4);
    assert_eq!(
        admin_first
            .iter()
            .map(|item| item.code.as_str())
            .collect::<Vec<_>>(),
        vec!["order-beta", "order-alpha"],
        "admin package listing must ignore curation and put newest-created first"
    );
    let (admin_second, admin_second_total) = service
        .list_skill_packages_page(
            tenant_id,
            organization_id,
            page(2, 2),
            None,
            &all_data,
            None,
        )
        .await
        .expect("list the second admin package page");
    assert_eq!(admin_second_total, 4);
    assert_eq!(
        admin_second
            .iter()
            .map(|item| item.code.as_str())
            .collect::<Vec<_>>(),
        vec!["order-mid", "order-old"]
    );

    let (marketplace_first, marketplace_total) = service
        .list_marketplace_skill_packages_page(
            tenant_id,
            organization_id,
            user_id,
            page(1, 2),
            None,
            &all_data,
            &all_roles,
        )
        .await
        .expect("list the first marketplace package page");
    assert_eq!(marketplace_total, 4);
    assert_eq!(
        marketplace_first
            .iter()
            .map(|item| item.code.as_str())
            .collect::<Vec<_>>(),
        vec!["order-old", "order-mid"],
        "marketplace package listing must keep featured and sort_weight priority"
    );
    let (marketplace_second, _) = service
        .list_marketplace_skill_packages_page(
            tenant_id,
            organization_id,
            user_id,
            page(2, 2),
            None,
            &all_data,
            &all_roles,
        )
        .await
        .expect("list the second marketplace package page");
    assert_eq!(
        marketplace_second
            .iter()
            .map(|item| item.code.as_str())
            .collect::<Vec<_>>(),
        vec!["order-beta", "order-alpha"],
        "unconfigured marketplace packages fall back to created_at DESC, id DESC"
    );

    let (hub_first, hub_total) = service
        .list_hub_skills_page(
            tenant_id,
            organization_id,
            user_id,
            page(1, 2),
            None,
            &all_data,
            &all_roles,
        )
        .await
        .expect("list the first marketplace skill page from the live statement");
    assert_eq!(hub_total, 4);
    assert_eq!(
        hub_first
            .iter()
            .map(|item| item.skill_key.as_str())
            .collect::<Vec<_>>(),
        vec!["skill.order-mid", "skill.order-old"],
        "the live marketplace skill page must put featured skills before newest-created"
    );
    let (hub_second, _) = service
        .list_hub_skills_page(
            tenant_id,
            organization_id,
            user_id,
            page(2, 2),
            None,
            &all_data,
            &all_roles,
        )
        .await
        .expect("list the second marketplace skill page from the live statement");
    assert_eq!(
        hub_second
            .iter()
            .map(|item| item.skill_key.as_str())
            .collect::<Vec<_>>(),
        vec!["skill.order-beta", "skill.order-alpha"]
    );

    refresh_catalog_card(pool)
        .await
        .expect("refresh the materialized catalog cards");
    let card_order: Vec<String> = sqlx::query_scalar(
        "SELECT skill_key FROM skill_catalog_card
         WHERE tenant_id = $1 ORDER BY catalog_rank",
    )
    .bind(tenant_id as i64)
    .fetch_all(pool)
    .await
    .expect("read the materialized catalog rank order");
    assert_eq!(
        card_order,
        vec![
            "skill.order-mid".to_string(),
            "skill.order-old".to_string(),
            "skill.order-beta".to_string(),
            "skill.order-alpha".to_string()
        ],
        "the materialized catalog rank must use the same featured + newest-created order"
    );
    let (card_first, card_total) = service
        .list_hub_skills_page(
            tenant_id,
            organization_id,
            user_id,
            page(1, 2),
            None,
            &all_data,
            &all_roles,
        )
        .await
        .expect("list the first marketplace skill page from the materialized cards");
    assert_eq!(card_total, 4);
    assert_eq!(
        card_first
            .iter()
            .map(|item| item.skill_key.as_str())
            .collect::<Vec<_>>(),
        vec!["skill.order-mid", "skill.order-old"]
    );

    let (category_first, category_total) = service
        .list_categories_page(tenant_id, 0, "skill_market", page(1, 2), None, false, None)
        .await
        .expect("list the first category page");
    assert_eq!(category_total, 5);
    assert_eq!(
        category_first
            .iter()
            .map(|item| item.code.as_str())
            .collect::<Vec<_>>(),
        vec!["zeta-zero-new", "alpha-zero-old"],
        "unconfigured category rows (sort_weight 0) must put newest-created first"
    );
    let (category_tail, _) = service
        .list_categories_page(tenant_id, 0, "skill_market", page(2, 2), None, false, None)
        .await
        .expect("list the second category page");
    assert_eq!(
        category_tail
            .iter()
            .map(|item| item.code.as_str())
            .collect::<Vec<_>>(),
        vec!["middle-weight-5", "beta-weight-10"],
        "configured category sort_weight must stay ahead of the newest tie-break"
    );
    let (category_last, _) = service
        .list_categories_page(tenant_id, 0, "skill_market", page(3, 2), None, false, None)
        .await
        .expect("list the last category page");
    assert_eq!(category_last.len(), 1);
    assert_eq!(category_last[0].code, "coding");

    service
        .move_category(
            tenant_id,
            0,
            newest_unconfigured.id,
            SkillCategoryMoveDirection::Down,
        )
        .await
        .expect("move the category that the listing shows first");
    let (moved_categories, _) = service
        .list_categories_page(tenant_id, 0, "skill_market", page(1, 10), None, false, None)
        .await
        .expect("list categories after moving the first row down");
    assert_eq!(
        moved_categories
            .iter()
            .map(|item| item.code.as_str())
            .collect::<Vec<_>>(),
        vec![
            "alpha-zero-old",
            "zeta-zero-new",
            "middle-weight-5",
            "beta-weight-10",
            "coding"
        ],
        "moving a category must use the same ordering that the listing shows"
    );

    let (capability_first, capability_total) = service
        .list_capabilities_page(tenant_id, 0, page(1, 2), None)
        .await
        .expect("list the first capability page");
    assert_eq!(capability_total, 4);
    assert_eq!(
        capability_first
            .iter()
            .map(|item| item.capability_key.as_str())
            .collect::<Vec<_>>(),
        vec!["zeta.new", "middle.mid"]
    );
    let (capability_second, _) = service
        .list_capabilities_page(tenant_id, 0, page(2, 2), None)
        .await
        .expect("list the second capability page");
    assert_eq!(
        capability_second
            .iter()
            .map(|item| item.capability_key.as_str())
            .collect::<Vec<_>>(),
        vec!["alpha.old", "project.read"]
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn postgres_default_list_orders() {
    let Some(context) = PostgresTestContext::from_env().await else {
        return;
    };

    verify_default_list_orders(&context.service, &context.pool).await;

    context.cleanup().await;
}

/// Package activation must use the artifact table's real lifecycle columns.
/// `skills_artifact` has no `deleted_at`; publication is represented by
/// `status = 'published'`, so a stale tombstone predicate turns both the
/// single-package and bulk enable guards into a database error (HTTP 500).
async fn verify_package_activation_artifact_guard(service: &SkillsService<SqlxSkillsRepository>) {
    let tenant_id = 73;
    service
        .create_category(category(tenant_id))
        .await
        .expect("create the category for the draft-artifact package");
    service
        .create_capability(capability(tenant_id))
        .await
        .expect("create the capability for the draft-artifact package");
    let mut draft_package = package(tenant_id, "draft-artifact");
    draft_package.status = SkillLifecycleStatus::Draft;
    let mut draft_artifact = artifact(tenant_id, 0, "1.0.0");
    draft_artifact.status = SkillArtifactStatus::Draft;
    draft_artifact.published_at = None;
    let draft = service
        .create_skill_package(draft_package, draft_artifact)
        .await
        .expect("create a draft package with a draft artifact");

    let mut enable_draft = draft.clone();
    enable_draft.status = SkillLifecycleStatus::Active;
    let error = service
        .update_skill_package(enable_draft)
        .await
        .expect_err("a draft artifact must not enable its package");
    assert!(
        matches!(
            &error,
            SkillsServiceError::InvalidArgument(message)
                if message == "an active package requires a published artifact"
        ),
        "single enable must return the business validation error, not a database error: {error:?}"
    );

    let mut disable_draft = draft.clone();
    disable_draft.status = SkillLifecycleStatus::Disabled;
    let disabled_draft = service
        .update_skill_package(disable_draft)
        .await
        .expect("disable the draft-artifact package");
    let error = service
        .set_skill_packages_status(tenant_id, 17, SkillLifecycleStatus::Active)
        .await
        .expect_err("bulk enable must reject a package whose only artifact is draft");
    assert!(
        matches!(
            &error,
            SkillsServiceError::InvalidArgument(message)
                if message == "bulk enable requires every disabled package to own a published artifact"
        ),
        "bulk enable must return the business validation error, not a database error: {error:?}"
    );
    let still_disabled = service
        .get_skill_package(tenant_id, 17, disabled_draft.id)
        .await
        .expect("reload the rejected package");
    assert_eq!(still_disabled.status, SkillLifecycleStatus::Disabled);

    let published_tenant_id = 74;
    service
        .create_category(category(published_tenant_id))
        .await
        .expect("create the category for the published-artifact package");
    service
        .create_capability(capability(published_tenant_id))
        .await
        .expect("create the capability for the published-artifact package");
    let created = service
        .create_skill_package(
            package(published_tenant_id, "published-artifact"),
            artifact(published_tenant_id, 0, "1.0.0"),
        )
        .await
        .expect("create a package with a published artifact");
    let mut disabled = created.clone();
    disabled.status = SkillLifecycleStatus::Disabled;
    let disabled = service
        .update_skill_package(disabled)
        .await
        .expect("disable the published-artifact package");
    let mut enabled = disabled.clone();
    enabled.status = SkillLifecycleStatus::Active;
    let enabled = service
        .update_skill_package(enabled)
        .await
        .expect("single enable must accept a published artifact");
    assert_eq!(enabled.status, SkillLifecycleStatus::Active);

    let mut disabled = enabled;
    disabled.status = SkillLifecycleStatus::Disabled;
    service
        .update_skill_package(disabled)
        .await
        .expect("disable the published-artifact package again");
    let moved = service
        .set_skill_packages_status(published_tenant_id, 17, SkillLifecycleStatus::Active)
        .await
        .expect("bulk enable must accept a published artifact");
    assert_eq!(moved, 1);
    let current = service
        .get_skill_package(published_tenant_id, 17, created.id)
        .await
        .expect("reload the bulk-enabled package");
    assert_eq!(current.status, SkillLifecycleStatus::Active);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn postgres_package_activation_artifact_guard() {
    let Some(context) = PostgresTestContext::from_env().await else {
        return;
    };

    verify_package_activation_artifact_guard(&context.service).await;

    context.cleanup().await;
}

/// Artifact editing updates metadata, source, capability bindings, and the
/// published/yanked lifecycle while refusing to strand an active package.
async fn verify_artifact_update_lifecycle(service: &SkillsService<SqlxSkillsRepository>) {
    let tenant_id = 75;
    service
        .create_category(category(tenant_id))
        .await
        .expect("create the category for artifact update");
    service
        .create_capability(capability(tenant_id))
        .await
        .expect("create the capability for artifact update");
    let mut draft_package = package(tenant_id, "artifact-update");
    draft_package.status = SkillLifecycleStatus::Draft;
    let mut draft_artifact = artifact(tenant_id, 0, "1.0.0");
    draft_artifact.status = SkillArtifactStatus::Draft;
    draft_artifact.published_at = None;
    let created = service
        .create_skill_package(draft_package, draft_artifact)
        .await
        .expect("create a draft package with a draft artifact");
    let (artifacts, _) = service
        .list_artifacts_page(tenant_id, 17, created.id, page(1, 10))
        .await
        .expect("list package artifact");
    let original = artifacts[0].clone();

    let mut unpublished = original.clone();
    unpublished.version_label = "1.1.0".to_string();
    unpublished.status = SkillArtifactStatus::Yanked;
    let rejected = service
        .update_artifact(tenant_id, 17, unpublished)
        .await
        .expect_err("a draft artifact cannot be yanked directly");
    assert!(matches!(rejected, SkillsServiceError::InvalidArgument(_)));

    let mut published = original.clone();
    published.version_label = "1.1.0".to_string();
    published.invocation_kind = SkillInvocationKind::ProcessAdapter;
    published.entrypoint = "SKILL.md".to_string();
    published.source = SkillArtifactSource::DriveDirectory {
        drive_uri: "drive://spaces/skills/nodes/artifact-updated".to_string(),
    };
    published.status = SkillArtifactStatus::Published;
    let updated = service
        .update_artifact(tenant_id, 17, published)
        .await
        .expect("publish the draft artifact with edited metadata");
    assert_eq!(updated.version_label, "1.1.0");
    assert_eq!(updated.entrypoint, "SKILL.md");
    assert_eq!(updated.invocation_kind, SkillInvocationKind::ProcessAdapter);
    assert_eq!(updated.status, SkillArtifactStatus::Published);
    assert!(updated.published_at.is_some());
    assert!(updated.yanked_at.is_none());
    assert!(matches!(
        updated.source,
        SkillArtifactSource::DriveDirectory { .. }
    ));

    let mut active = created.clone();
    active.status = SkillLifecycleStatus::Active;
    let active = service
        .update_skill_package(active)
        .await
        .expect("enable the package now that its artifact is published");

    let mut strand = updated.clone();
    strand.status = SkillArtifactStatus::Yanked;
    let blocked = service
        .update_artifact(tenant_id, 17, strand)
        .await
        .expect_err("an active package cannot lose its only published artifact");
    assert!(matches!(
        blocked,
        SkillsServiceError::InvalidArgument(message)
            if message == "an active package requires a published artifact"
    ));

    let second = service
        .create_artifact(tenant_id, 17, artifact(tenant_id, active.id, "2.0.0"))
        .await
        .expect("add a second published artifact");
    let mut yank_first = updated.clone();
    yank_first.status = SkillArtifactStatus::Yanked;
    let yanked = service
        .update_artifact(tenant_id, 17, yank_first)
        .await
        .expect("yank the first artifact while another published artifact remains");
    assert_eq!(yanked.status, SkillArtifactStatus::Yanked);
    assert!(yanked.yanked_at.is_some());
    assert_eq!(second.status, SkillArtifactStatus::Published);

    let mut restore = yanked.clone();
    restore.status = SkillArtifactStatus::Published;
    let restored = service
        .update_artifact(tenant_id, 17, restore)
        .await
        .expect("a yanked artifact can be republished");
    assert_eq!(restored.status, SkillArtifactStatus::Published);
    assert!(restored.yanked_at.is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn postgres_artifact_update_lifecycle() {
    let Some(context) = PostgresTestContext::from_env().await else {
        return;
    };

    verify_artifact_update_lifecycle(&context.service).await;

    context.cleanup().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn postgres_package_summary_aggregates_filters_and_scope() {
    let Some(context) = PostgresTestContext::from_env().await else {
        return;
    };

    verify_package_summary_aggregates_filters_and_scope(&context.service).await;

    context.cleanup().await;
}

/// Regression for the two server-resolved login scopes: an ORGANIZATION login
/// reads and writes only its own positive organization, a TENANT login binds
/// the tenant-global sentinel `0`, categories are exact-scope resources with
/// no tenant-global/platform fallback, the read-only capability catalog keeps
/// its declared fallback, and curated shelves / visibility policies are
/// exact-scope resources.
async fn verify_login_scope_isolation(
    service: &SkillsService<SqlxSkillsRepository>,
    pool: &PgPool,
) {
    let tenant_id = 59;
    let org_a = 31;
    let org_b = 32;

    // Create org B's rows first so a lookup that ignores organization ordering
    // would resolve B's lower id instead of A's own row.
    let mut cat_b = category(tenant_id);
    cat_b.organization_id = org_b;
    let cat_b = service
        .create_category(cat_b)
        .await
        .expect("create org B category");
    let mut cat_a = category(tenant_id);
    cat_a.organization_id = org_a;
    let cat_a = service
        .create_category(cat_a)
        .await
        .expect("create org A category");
    let mut cat_a_second = category(tenant_id);
    cat_a_second.organization_id = org_a;
    cat_a_second.code = "coding-extra".to_string();
    cat_a_second.name = "Coding extra".to_string();
    cat_a_second.sort_weight = 20;
    let cat_a_second = service
        .create_category(cat_a_second)
        .await
        .expect("create org A second category");

    let mut shared_cat = category(tenant_id);
    shared_cat.organization_id = 0;
    shared_cat.code = "shared-taxonomy".to_string();
    shared_cat.name = "Shared taxonomy".to_string();
    let shared_cat = service
        .create_category(shared_cat)
        .await
        .expect("create tenant-global category");
    let mut platform_cat = category(0);
    platform_cat.organization_id = 0;
    platform_cat.code = "platform-taxonomy".to_string();
    platform_cat.name = "Platform taxonomy".to_string();
    let platform_cat = service
        .create_category(platform_cat)
        .await
        .expect("create platform category");

    let mut cap_b = capability(tenant_id);
    cap_b.organization_id = org_b;
    cap_b.capability_key = "shared.cap".to_string();
    let cap_b = service
        .create_capability(cap_b)
        .await
        .expect("create org B capability");
    let mut cap_a = capability(tenant_id);
    cap_a.organization_id = org_a;
    cap_a.capability_key = "shared.cap".to_string();
    let cap_a = service
        .create_capability(cap_a)
        .await
        .expect("create org A capability");
    let mut cap_shared = capability(tenant_id);
    cap_shared.organization_id = 0;
    cap_shared.capability_key = "shared.cap".to_string();
    let cap_shared = service
        .create_capability(cap_shared)
        .await
        .expect("create tenant-global capability");
    let mut cap_platform = capability(0);
    cap_platform.organization_id = 0;
    cap_platform.capability_key = "platform.cap".to_string();
    let cap_platform = service
        .create_capability(cap_platform)
        .await
        .expect("create platform capability");

    // Org A's package must resolve its own category/capability rows even though
    // org B and the shared tiers carry the same codes and lower ids.
    let mut pkg_a = package(tenant_id, "scope-org-a");
    pkg_a.organization_id = org_a;
    pkg_a.categories = vec!["coding".to_string()];
    let mut artifact_a = artifact(tenant_id, 0, "1.0.0");
    artifact_a.capability_keys = vec!["shared.cap".to_string()];
    let pkg_a = service
        .create_skill_package(pkg_a, artifact_a)
        .await
        .expect("create org A package");

    let skill_a: i64 = sqlx::query_scalar(
        "SELECT id FROM skills_definition WHERE tenant_id=$1 AND package_id=$2",
    )
    .bind(tenant_id as i64)
    .bind(pkg_a.id as i64)
    .fetch_one(pool)
    .await
    .expect("read org A skill id");
    let bound_category_org: i64 = sqlx::query_scalar(
        "SELECT c.organization_id
         FROM skills_category_binding b
         JOIN skills_category c ON c.id = b.category_id
         WHERE b.skill_id = $1 AND c.code = 'coding'",
    )
    .bind(skill_a)
    .fetch_one(pool)
    .await
    .expect("read org A category binding");
    assert_eq!(bound_category_org, org_a as i64);
    let bound_capability: i64 = sqlx::query_scalar(
        "SELECT c.id
         FROM skills_artifact_capability ac
         JOIN skills_capability c ON c.id = ac.capability_id
         WHERE ac.artifact_id = (
             SELECT id FROM skills_artifact WHERE tenant_id=$1 AND package_id=$2
         ) AND c.capability_key = 'shared.cap'",
    )
    .bind(tenant_id as i64)
    .bind(pkg_a.id as i64)
    .fetch_one(pool)
    .await
    .expect("read org A capability binding");
    assert_eq!(bound_capability, cap_a.id as i64);

    let mut pkg_b = package(tenant_id, "scope-org-b");
    pkg_b.organization_id = org_b;
    pkg_b.categories = vec!["coding".to_string()];
    let mut artifact_b = artifact(tenant_id, 0, "1.0.0");
    artifact_b.capability_keys = vec!["shared.cap".to_string()];
    let pkg_b = service
        .create_skill_package(pkg_b, artifact_b)
        .await
        .expect("create org B package");
    let skill_b: i64 = sqlx::query_scalar(
        "SELECT id FROM skills_definition WHERE tenant_id=$1 AND package_id=$2",
    )
    .bind(tenant_id as i64)
    .bind(pkg_b.id as i64)
    .fetch_one(pool)
    .await
    .expect("read org B skill id");
    let bound_b_category_org: i64 = sqlx::query_scalar(
        "SELECT c.organization_id
         FROM skills_category_binding b
         JOIN skills_category c ON c.id = b.category_id
         WHERE b.skill_id = $1 AND c.code = 'coding'",
    )
    .bind(skill_b)
    .fetch_one(pool)
    .await
    .expect("read org B category binding");
    assert_eq!(bound_b_category_org, org_b as i64);
    let bound_b_capability: i64 = sqlx::query_scalar(
        "SELECT c.id
         FROM skills_artifact_capability ac
         JOIN skills_capability c ON c.id = ac.capability_id
         WHERE ac.artifact_id = (
             SELECT id FROM skills_artifact WHERE tenant_id=$1 AND package_id=$2
         ) AND c.capability_key = 'shared.cap'",
    )
    .bind(tenant_id as i64)
    .bind(pkg_b.id as i64)
    .fetch_one(pool)
    .await
    .expect("read org B capability binding");
    assert_eq!(bound_b_capability, cap_b.id as i64);

    // TENANT login (organization 0) resolves tenant-global and platform-global
    // tiers only; org-specific rows of another organization are unreachable.
    let mut pkg_tenant = package(tenant_id, "scope-tenant");
    pkg_tenant.organization_id = 0;
    pkg_tenant.categories = vec!["shared-taxonomy".to_string()];
    let mut artifact_tenant = artifact(tenant_id, 0, "1.0.0");
    artifact_tenant.capability_keys = vec!["shared.cap".to_string()];
    let pkg_tenant = service
        .create_skill_package(pkg_tenant, artifact_tenant)
        .await
        .expect("create tenant-global package");
    let tenant_skill: i64 = sqlx::query_scalar(
        "SELECT id FROM skills_definition WHERE tenant_id=$1 AND package_id=$2",
    )
    .bind(tenant_id as i64)
    .bind(pkg_tenant.id as i64)
    .fetch_one(pool)
    .await
    .expect("read tenant-global skill id");
    let tenant_category: i64 = sqlx::query_scalar(
        "SELECT category_id FROM skills_category_binding WHERE skill_id=$1",
    )
    .bind(tenant_skill)
    .fetch_one(pool)
    .await
    .expect("read tenant-global category binding");
    assert_eq!(tenant_category, shared_cat.id as i64);
    let tenant_capability: i64 = sqlx::query_scalar(
        "SELECT c.id
         FROM skills_artifact_capability ac
         JOIN skills_capability c ON c.id = ac.capability_id
         WHERE ac.artifact_id = (
             SELECT id FROM skills_artifact WHERE tenant_id=$1 AND package_id=$2
         ) AND c.capability_key = 'shared.cap'",
    )
    .bind(tenant_id as i64)
    .bind(pkg_tenant.id as i64)
    .fetch_one(pool)
    .await
    .expect("read tenant-global capability binding");
    assert_eq!(tenant_capability, cap_shared.id as i64);

    let mut pkg_tenant_cross = package(tenant_id, "scope-tenant-cross");
    pkg_tenant_cross.organization_id = 0;
    pkg_tenant_cross.categories = vec!["coding".to_string()];
    let mut artifact_cross = artifact(tenant_id, 0, "1.0.0");
    artifact_cross.capability_keys = Vec::new();
    let cross_error = service
        .create_skill_package(pkg_tenant_cross, artifact_cross)
        .await
        .expect_err("TENANT login cannot bind another organization's category");
    assert!(matches!(cross_error, SkillsServiceError::InvalidArgument(_)));

    // Categories are exact-scope: org A binds only its own category row even
    // when a tenant-global or platform-global category shares a code, and the
    // capability catalog keeps its declared read-only platform fallback.
    let mut pkg_platform = package(tenant_id, "scope-capability-fallback");
    pkg_platform.organization_id = org_a;
    pkg_platform.categories = vec!["coding".to_string()];
    let mut artifact_platform = artifact(tenant_id, 0, "1.0.0");
    artifact_platform.capability_keys = vec!["platform.cap".to_string()];
    let pkg_platform = service
        .create_skill_package(pkg_platform, artifact_platform)
        .await
        .expect("org A can resolve its own category and the platform capability tier");
    let platform_skill: i64 = sqlx::query_scalar(
        "SELECT id FROM skills_definition WHERE tenant_id=$1 AND package_id=$2",
    )
    .bind(tenant_id as i64)
    .bind(pkg_platform.id as i64)
    .fetch_one(pool)
    .await
    .expect("read platform-bound skill id");
    let platform_category: i64 = sqlx::query_scalar(
        "SELECT category_id FROM skills_category_binding WHERE skill_id=$1",
    )
    .bind(platform_skill)
    .fetch_one(pool)
    .await
    .expect("read platform category binding");
    assert_eq!(platform_category, cat_a.id as i64);
    let platform_capability: i64 = sqlx::query_scalar(
        "SELECT c.id
         FROM skills_artifact_capability ac
         JOIN skills_capability c ON c.id = ac.capability_id
         WHERE ac.artifact_id = (
             SELECT id FROM skills_artifact WHERE tenant_id=$1 AND package_id=$2
         ) AND c.capability_key = 'platform.cap'",
    )
    .bind(tenant_id as i64)
    .bind(pkg_platform.id as i64)
    .fetch_one(pool)
    .await
    .expect("read platform capability binding");
    assert_eq!(platform_capability, cap_platform.id as i64);

    for code in ["shared-taxonomy", "platform-taxonomy"] {
        let mut cross_category = package(tenant_id, &format!("scope-org-a-{code}"));
        cross_category.organization_id = org_a;
        cross_category.categories = vec![code.to_string()];
        let cross_error = service
            .create_skill_package(cross_category, artifact(tenant_id, 0, "1.0.0"))
            .await
            .expect_err("org A cannot bind a category outside its own organization scope");
        assert!(matches!(cross_error, SkillsServiceError::InvalidArgument(_)));
    }
    let mut cross_tenant_platform = package(tenant_id, "scope-tenant-platform");
    cross_tenant_platform.organization_id = 0;
    cross_tenant_platform.categories = vec!["platform-taxonomy".to_string()];
    let cross_tenant_error = service
        .create_skill_package(cross_tenant_platform, artifact(tenant_id, 0, "1.0.0"))
        .await
        .expect_err("TENANT login cannot bind the platform-global category tier");
    assert!(matches!(
        cross_tenant_error,
        SkillsServiceError::InvalidArgument(_)
    ));

    let all_data = CatalogViewFilter::all_data();
    let (org_a_packages, org_a_total) = service
        .list_skill_packages_page(tenant_id, org_a, page(1, 50), None, &all_data, None)
        .await
        .expect("list org A packages");
    assert!(org_a_packages.iter().all(|row| row.organization_id == org_a));
    assert!(org_a_packages.iter().any(|row| row.id == pkg_a.id));
    assert!(!org_a_packages.iter().any(|row| row.id == pkg_b.id));
    assert!(!org_a_packages.iter().any(|row| row.id == pkg_tenant.id));
    assert_eq!(org_a_total as usize, org_a_packages.len());
    let org_a_summary = service
        .summarize_skill_packages(tenant_id, org_a, None, &all_data, None)
        .await
        .expect("summarize org A packages");
    assert_eq!(org_a_summary.total, org_a_total);

    let (tenant_packages, _) = service
        .list_skill_packages_page(tenant_id, 0, page(1, 50), None, &all_data, None)
        .await
        .expect("list tenant-global packages");
    assert!(tenant_packages.iter().all(|row| row.organization_id == 0));
    assert!(tenant_packages.iter().any(|row| row.id == pkg_tenant.id));
    assert!(!tenant_packages.iter().any(|row| row.id == pkg_a.id));
    assert!(matches!(
        service
            .get_skill_package(tenant_id, org_b, pkg_a.id)
            .await,
        Err(SkillsServiceError::NotFound(_))
    ));
    assert!(matches!(
        service.get_skill_package(tenant_id, 0, pkg_a.id).await,
        Err(SkillsServiceError::NotFound(_))
    ));
    let mut cross_scope_update = pkg_a.clone();
    cross_scope_update.organization_id = org_b;
    assert!(service.update_skill_package(cross_scope_update).await.is_err());

    let (org_a_categories, _) = service
        .list_categories_page(
            tenant_id,
            org_a,
            "skill_market",
            page(1, 100),
            None,
            false,
            None,
        )
        .await
        .expect("list org A categories");
    assert!(org_a_categories.iter().any(|row| row.id == cat_a.id));
    assert!(org_a_categories.iter().any(|row| row.id == cat_a_second.id));
    assert!(!org_a_categories.iter().any(|row| row.id == shared_cat.id));
    assert!(!org_a_categories.iter().any(|row| row.id == platform_cat.id));
    assert!(!org_a_categories.iter().any(|row| row.id == cat_b.id));
    assert_eq!(org_a_categories.len(), 2);
    assert!(org_a_categories
        .iter()
        .all(|row| row.organization_id == org_a && row.tenant_id == tenant_id));
    let (tenant_categories, _) = service
        .list_categories_page(
            tenant_id,
            0,
            "skill_market",
            page(1, 100),
            None,
            false,
            None,
        )
        .await
        .expect("list tenant-global categories");
    assert!(tenant_categories.iter().any(|row| row.id == shared_cat.id));
    assert!(!tenant_categories.iter().any(|row| row.id == platform_cat.id));
    assert!(!tenant_categories.iter().any(|row| row.id == cat_a.id));
    assert!(!tenant_categories.iter().any(|row| row.id == cat_b.id));
    assert_eq!(tenant_categories.len(), 1);
    assert!(tenant_categories
        .iter()
        .all(|row| row.organization_id == 0 && row.tenant_id == tenant_id));
    for category_id in [shared_cat.id, platform_cat.id] {
        assert!(matches!(
            service.get_category(tenant_id, org_a, category_id).await,
            Err(SkillsServiceError::NotFound(_))
        ));
    }
    assert!(matches!(
        service.get_category(tenant_id, org_a, cat_b.id).await,
        Err(SkillsServiceError::NotFound(_))
    ));
    assert!(matches!(
        service
            .get_category(tenant_id, 0, platform_cat.id)
            .await,
        Err(SkillsServiceError::NotFound(_))
    ));

    let (org_a_capabilities, _) = service
        .list_capabilities_page(tenant_id, org_a, page(1, 100), None)
        .await
        .expect("list org A capabilities");
    assert!(org_a_capabilities.iter().any(|row| row.id == cap_a.id));
    assert!(org_a_capabilities.iter().any(|row| row.id == cap_shared.id));
    assert!(org_a_capabilities.iter().any(|row| row.id == cap_platform.id));
    assert!(!org_a_capabilities.iter().any(|row| row.id == cap_b.id));
    let (tenant_capabilities, _) = service
        .list_capabilities_page(tenant_id, 0, page(1, 100), None)
        .await
        .expect("list tenant-global capabilities");
    assert!(tenant_capabilities.iter().any(|row| row.id == cap_shared.id));
    assert!(tenant_capabilities.iter().any(|row| row.id == cap_platform.id));
    assert!(!tenant_capabilities.iter().any(|row| row.id == cap_a.id));
    assert!(!tenant_capabilities.iter().any(|row| row.id == cap_b.id));

    // Category ordering only reorders the caller's own sibling tier.
    service
        .move_category(
            tenant_id,
            org_a,
            cat_a.id,
            SkillCategoryMoveDirection::Down,
        )
        .await
        .expect("move org A category among its own siblings");
    let (moved_categories, _) = service
        .list_categories_page(
            tenant_id,
            org_a,
            "skill_market",
            page(1, 100),
            None,
            false,
            None,
        )
        .await
        .expect("reload org A categories after move");
    let moved_a = moved_categories
        .iter()
        .find(|row| row.id == cat_a.id)
        .expect("moved org A category");
    let moved_second = moved_categories
        .iter()
        .find(|row| row.id == cat_a_second.id)
        .expect("second org A category");
    assert!(
        moved_second.sort_weight < moved_a.sort_weight,
        "move must reorder org A's own siblings: {moved_second:?} vs {moved_a:?}"
    );
    assert!(
        !moved_categories.iter().any(|row| row.id == shared_cat.id),
        "a shared tenant-global category must not appear in an organization login's list"
    );
    assert!(
        !moved_categories.iter().any(|row| row.id == platform_cat.id),
        "a platform-global category must not appear in an organization login's list"
    );

    // The category-reference count used by delete binds the resolved scope:
    // a stale/forged binding owned by org B must not block deleting org A's
    // otherwise unreferenced category.
    let mut empty_category = category(tenant_id);
    empty_category.organization_id = org_a;
    empty_category.code = "empty-category".to_string();
    empty_category.name = "Empty category".to_string();
    let empty_category = service
        .create_category(empty_category)
        .await
        .expect("create unreferenced org A category");
    sqlx::query(
        "INSERT INTO skills_category_binding (id, tenant_id, skill_id, category_id)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(9_000_000_001_i64)
    .bind(tenant_id as i64)
    .bind(skill_b)
    .bind(empty_category.id as i64)
    .execute(pool)
    .await
    .expect("seed a cross-organization stale binding");
    service
        .delete_category(tenant_id, org_a, empty_category.id)
        .await
        .expect("org B's stale binding must not block org A's category delete");

    // Curated shelves and visibility policies are exact-scope resources, not
    // tenant-global fallbacks: each login sees and mutates only its own tier.
    let mut shelf_a = featured_command(
        "item",
        vec![featured_member("com.sdkwork.skills.scope-org-a", 10, None)],
    );
    shelf_a.shelf_code = "primary".to_string();
    let shelf_a = service
        .upsert_featured_shelf(tenant_id, org_a, 23, &shelf_a)
        .await
        .expect("create org A shelf");
    let mut shelf_b = featured_command(
        "item",
        vec![featured_member("com.sdkwork.skills.scope-org-b", 10, None)],
    );
    shelf_b.shelf_code = "primary".to_string();
    let shelf_b = service
        .upsert_featured_shelf(tenant_id, org_b, 24, &shelf_b)
        .await
        .expect("create org B shelf");
    let mut shelf_tenant = featured_command(
        "item",
        vec![featured_member("com.sdkwork.skills.scope-tenant", 10, None)],
    );
    shelf_tenant.shelf_code = "primary".to_string();
    let shelf_tenant = service
        .upsert_featured_shelf(tenant_id, 0, 25, &shelf_tenant)
        .await
        .expect("create tenant-global shelf");
    let shelves_a = service
        .list_featured_shelves_admin(tenant_id, org_a, "skill")
        .await
        .expect("list org A shelves");
    assert_eq!(shelves_a.len(), 1);
    assert_eq!(shelves_a[0].shelf.id, shelf_a.shelf.id);
    assert_eq!(shelves_a[0].organization_id, org_a);
    let shelves_b = service
        .list_featured_shelves_admin(tenant_id, org_b, "skill")
        .await
        .expect("list org B shelves");
    assert_eq!(shelves_b.len(), 1);
    assert_eq!(shelves_b[0].shelf.id, shelf_b.shelf.id);
    let shelves_tenant = service
        .list_featured_shelves_admin(tenant_id, 0, "skill")
        .await
        .expect("list tenant-global shelves");
    assert_eq!(shelves_tenant.len(), 1);
    assert_eq!(shelves_tenant[0].shelf.id, shelf_tenant.shelf.id);
    let consumer_shelves = service
        .list_featured_shelves(tenant_id, org_a, "skill")
        .await
        .expect("list org A consumer shelves");
    assert_eq!(consumer_shelves.len(), 1);
    assert_eq!(consumer_shelves[0].id, shelf_a.shelf.id);

    let policy_a = service
        .update_visibility_policy(tenant_id, org_a, true, 0, 23)
        .await
        .expect("enable org A visibility policy");
    assert!(policy_a.role_restriction_enabled);
    let policy_b = service
        .get_visibility_policy(tenant_id, org_b)
        .await
        .expect("read org B visibility policy");
    assert!(!policy_b.role_restriction_enabled);
    let policy_tenant = service
        .get_visibility_policy(tenant_id, 0)
        .await
        .expect("read tenant-global visibility policy");
    assert!(!policy_tenant.role_restriction_enabled);

    // Bulk status flips stay inside the resolved organization scope.
    let moved = service
        .set_skill_packages_status(tenant_id, org_b, SkillLifecycleStatus::Disabled)
        .await
        .expect("disable org B packages");
    assert_eq!(moved, 1);
    let org_a_package = service
        .get_skill_package(tenant_id, org_a, pkg_a.id)
        .await
        .expect("org A package still readable");
    assert_eq!(org_a_package.status, SkillLifecycleStatus::Active);
    let org_b_package = service
        .get_skill_package(tenant_id, org_b, pkg_b.id)
        .await
        .expect("org B package still readable");
    assert_eq!(org_b_package.status, SkillLifecycleStatus::Disabled);

    // The app-side install guard binds the same visibility matrix: org B
    // cannot install org A's organization-only package, org A can.
    let mut hidden_package = package(tenant_id, "scope-org-a-hidden");
    hidden_package.organization_id = org_a;
    hidden_package.visibility = SkillVisibility::Organization;
    hidden_package.categories = vec!["coding".to_string()];
    let mut hidden_artifact = artifact(tenant_id, 0, "1.0.0");
    hidden_artifact.capability_keys = Vec::new();
    let hidden_package = service
        .create_skill_package(hidden_package, hidden_artifact)
        .await
        .expect("create org A organization-only package");
    let hidden_artifact_id: i64 = sqlx::query_scalar(
        "SELECT id FROM skills_artifact WHERE tenant_id=$1 AND package_id=$2",
    )
    .bind(tenant_id as i64)
    .bind(hidden_package.id as i64)
    .fetch_one(pool)
    .await
    .expect("read organization-only package artifact id");
    let mut foreign_install = installation(
        tenant_id,
        hidden_package.id,
        hidden_artifact_id as u64,
        SkillInstallationSubjectKind::Organization,
        org_b,
    );
    foreign_install.organization_id = org_b;
    foreign_install.installed_by_user_id = 24;
    assert!(
        service.install_skill(foreign_install).await.is_err(),
        "org B must not install org A's organization-only package"
    );
    let mut own_install = installation(
        tenant_id,
        hidden_package.id,
        hidden_artifact_id as u64,
        SkillInstallationSubjectKind::Organization,
        org_a,
    );
    own_install.organization_id = org_a;
    service
        .install_skill(own_install)
        .await
        .expect("org A installs its own organization-only package");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn postgres_login_scope_isolation_contracts() {
    let Some(context) = PostgresTestContext::from_env().await else {
        return;
    };

    verify_login_scope_isolation(&context.service, &context.pool).await;

    context.cleanup().await;
}
