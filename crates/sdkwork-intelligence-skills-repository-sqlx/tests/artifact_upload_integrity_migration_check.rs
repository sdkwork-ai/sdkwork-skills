use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

/// Pre-0013 artifact table shape: the legacy columns exist but the insert
/// path left them NULL for archive-backed sources.
const PRE_INTEGRITY_ARTIFACT_TABLE: &str = r#"
CREATE TABLE skills_artifact (
    id BIGINT NOT NULL PRIMARY KEY,
    uuid VARCHAR(96) NOT NULL,
    tenant_id BIGINT NOT NULL,
    package_id BIGINT NOT NULL,
    version_label VARCHAR(128) NOT NULL,
    source_json TEXT NOT NULL,
    artifact_ref TEXT,
    checksum_sha256 VARCHAR(64),
    size_bytes BIGINT,
    invocation_kind VARCHAR(64) NOT NULL,
    entrypoint VARCHAR(255) NOT NULL,
    input_schema_json TEXT NOT NULL DEFAULT '{}',
    output_schema_json TEXT NOT NULL DEFAULT '{}',
    config_schema_json TEXT NOT NULL DEFAULT '{}',
    default_config_json TEXT NOT NULL DEFAULT '{}',
    security_profile_id VARCHAR(128),
    status VARCHAR(16) NOT NULL DEFAULT 'draft',
    published_at TIMESTAMPTZ,
    yanked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT ck_skills_artifact_source_kind CHECK (source_json::jsonb ->> 'kind' IN ('drive_file', 'drive_directory', 'git', 'skillhub', 'upload'))
);
"#;

const MIGRATION: &str = include_str!(
    "../../../database/migrations/postgres/0013_skills_artifact_source_integrity.up.sql"
);

fn upload_source(checksum: &str, size: &str) -> String {
    format!(
        r#"{{"kind":"upload","storageKey":"{checksum}.zip","checksumSha256":"{checksum}","sizeBytes":"{size}"}}"#
    )
}

/// 0013 backfills the legacy columns from `source_json` and then pins the
/// upload descriptor shape: a row whose storage key, checksum column, and
/// size disagree is rejected by the database itself.
#[tokio::test]
async fn backfills_and_enforces_upload_source_integrity() {
    let database_url = match std::env::var("SDKWORK_SKILLS_POSTGRES_URL") {
        Ok(value) if !value.trim().is_empty() => value,
        _ => return,
    };
    let admin_pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(&database_url)
        .await
        .expect("connect migration test database");
    let schema = format!(
        "skills_upload_integrity_check_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    );
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin_pool)
        .await
        .expect("create migration test schema");
    let pool: PgPool = PgPoolOptions::new()
        .max_connections(1)
        .connect(&database_url)
        .await
        .expect("connect migration test pool");
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "SET search_path TO \"{schema}\""
    )))
    .execute(&pool)
    .await
    .expect("set migration test search path");

    sqlx::raw_sql(PRE_INTEGRITY_ARTIFACT_TABLE)
        .execute(&pool)
        .await
        .expect("create pre-integrity artifact table");

    let checksum = "a".repeat(64);
    sqlx::query(
        "INSERT INTO skills_artifact (
             id, uuid, tenant_id, package_id, version_label, source_json,
             invocation_kind, entrypoint, status
         ) VALUES (1, 'artifact-upload', 1, 1, '1.0.0', $1, 'local-workflow', 'SKILL.md', 'published')",
    )
    .bind(upload_source(&checksum, "1024"))
    .execute(&pool)
    .await
    .expect("insert pre-integrity upload artifact");

    sqlx::raw_sql(MIGRATION)
        .execute(&pool)
        .await
        .expect("apply upload integrity migration");

    let (artifact_ref, checksum_column, size_column): (String, String, i64) = sqlx::query_as(
        "SELECT artifact_ref, checksum_sha256, size_bytes FROM skills_artifact WHERE id=1",
    )
    .fetch_one(&pool)
    .await
    .expect("read backfilled legacy columns");
    assert_eq!(format!("{checksum}.zip"), artifact_ref);
    assert_eq!(checksum, checksum_column);
    assert_eq!(1024, size_column);

    // A phantom upload whose columns disagree with its descriptor is rejected.
    let phantom_checksum = "b".repeat(64);
    let phantom = sqlx::query(
        "INSERT INTO skills_artifact (
             id, uuid, tenant_id, package_id, version_label, source_json,
             artifact_ref, checksum_sha256, size_bytes,
             invocation_kind, entrypoint, status
         ) VALUES (2, 'artifact-phantom', 1, 1, '1.0.0', $1, $2, $3, 1024, 'local-workflow', 'SKILL.md', 'draft')",
    )
    .bind(upload_source(&phantom_checksum, "1024"))
    .bind(format!("{}.zip", "c".repeat(64)))
    .bind(phantom_checksum.clone())
    .execute(&pool)
    .await;
    assert!(phantom.is_err(), "mismatched storage key must be rejected");

    // An archive beyond the service bound is rejected even when consistent.
    let oversized_checksum = "d".repeat(64);
    let oversized = sqlx::query(
        "INSERT INTO skills_artifact (
             id, uuid, tenant_id, package_id, version_label, source_json,
             artifact_ref, checksum_sha256, size_bytes,
             invocation_kind, entrypoint, status
         ) VALUES (3, 'artifact-oversized', 1, 1, '1.0.0', $1, $2, $3, 10485761, 'local-workflow', 'SKILL.md', 'draft')",
    )
    .bind(upload_source(&oversized_checksum, "10485761"))
    .bind(format!("{oversized_checksum}.zip"))
    .bind(oversized_checksum)
    .execute(&pool)
    .await;
    assert!(oversized.is_err(), "oversized upload must be rejected");

    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA \"{schema}\" CASCADE"
    )))
    .execute(&admin_pool)
    .await
    .expect("drop migration test schema");
    admin_pool.close().await;
}
