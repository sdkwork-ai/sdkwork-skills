use std::path::PathBuf;
use std::sync::Arc;

use sdkwork_database_config::{DatabaseConfig, DatabaseEngine};
use sdkwork_database_drift::DriftEngine;
use sdkwork_database_id::{
    NodeAllocatorConfig, NodeLease, SnowflakeIdGenerator, SnowflakeNodeAllocator,
};
use sdkwork_database_lifecycle::{lifecycle_options_from_env, LifecycleOrchestrator};
use sdkwork_database_spi::{DatabaseAssetProvider, DatabaseManifest, DefaultDatabaseModule};
use sdkwork_database_sqlx::{create_pool_from_config, DatabasePool};

pub const MODULE_ID: &str = "skills";
const PROCESS_SERVICE_NAME: &str = "sdkwork-skills";

#[derive(Clone)]
pub struct SkillsDatabaseHost {
    pool: DatabasePool,
    postgres_pool: sqlx::PgPool,
    module: Arc<DefaultDatabaseModule>,
    id_generator: SnowflakeIdGenerator,
    node_lease: NodeLease,
}

impl SkillsDatabaseHost {
    pub fn pool(&self) -> &DatabasePool {
        &self.pool
    }

    pub fn postgres_pool(&self) -> &sqlx::PgPool {
        &self.postgres_pool
    }

    pub fn module(&self) -> Arc<DefaultDatabaseModule> {
        self.module.clone()
    }

    pub fn id_generator(&self) -> &SnowflakeIdGenerator {
        &self.id_generator
    }

    pub fn node_lease(&self) -> &NodeLease {
        &self.node_lease
    }
}

pub async fn bootstrap_skills_database(pool: DatabasePool) -> Result<SkillsDatabaseHost, String> {
    let postgres_pool = pool
        .as_postgres()
        .cloned()
        .ok_or_else(|| unsupported_database_engine(pool.engine()))?;
    let app_root = resolve_app_root();
    let module = Arc::new(
        DefaultDatabaseModule::from_app_root(&app_root)
            .map_err(|error| format!("load skills database module failed: {error}"))?,
    );
    let manifest = DatabaseManifest::from_file(module.manifest_path())
        .map_err(|error| format!("read skills database manifest failed: {error}"))?;
    let options = lifecycle_options_from_env("SKILLS", &manifest);
    let orchestrator =
        LifecycleOrchestrator::new(pool.clone(), module.clone()).with_applied_by("sdkwork-skills");

    orchestrator
        .init()
        .await
        .map_err(|error| format!("skills database init failed: {error}"))?;

    if options.auto_migrate {
        orchestrator
            .migrate()
            .await
            .map_err(|error| format!("skills database migrate failed: {error}"))?;
    }

    // A deployed database is migrated but never initialized otherwise: without
    // this the marketplace, category and artifact seeds stay unapplied and the
    // skills catalog serves empty pages, so nothing can be installed. The
    // lifecycle ledger makes the step a no-op once the seeds are recorded.
    if options.seed_on_boot {
        let applied = orchestrator
            .seed(&options.seed_locale, &options.seed_profile)
            .await
            .map_err(|error| format!("skills database seed failed: {error}"))?;
        tracing::info!(
            locale = %options.seed_locale.0,
            profile = %options.seed_profile.0,
            applied,
            "skills database seed applied"
        );
    }

    // DATABASE_SPEC §35: readiness must fail when required migrations are
    // missing or the schema drifts from the contract. Drift is observation only
    // (DATABASE_FRAMEWORK_SPEC §4.2); repair runs `db:migrate`. This gate must
    // run before the Snowflake node lease is allocated so a drifted schema fails
    // startup instead of consuming a lease and then surfacing as a request-time
    // error against a surface the composition layer already declared as served
    // (DATABASE_FRAMEWORK_SPEC §4.4.1).
    let drift = DriftEngine::new(pool.clone(), module.clone())
        .analyze()
        .await
        .map_err(|error| format!("skills database drift check failed: {error}"))?;
    if drift.summary.error > 0 {
        let details = drift
            .diffs
            .iter()
            .filter(|diff| diff.severity == "error")
            .take(5)
            .map(|diff| diff.message.as_str())
            .collect::<Vec<_>>()
            .join("; ");
        return Err(format!(
            "skills database schema drift detected ({} error(s)): {details}. Run `pnpm db:migrate` and then `pnpm db:drift:check`",
            drift.summary.error
        ));
    }

    let allocator_config = NodeAllocatorConfig::from_service_name(PROCESS_SERVICE_NAME);
    let (id_generator, node_lease) =
        SnowflakeNodeAllocator::allocate_process_generator(&pool, &allocator_config)
            .await
            .map_err(|error| format!("allocate Skills Snowflake node lease failed: {error}"))?;

    Ok(SkillsDatabaseHost {
        pool,
        postgres_pool,
        module,
        id_generator,
        node_lease,
    })
}

pub async fn bootstrap_skills_database_from_env() -> Result<SkillsDatabaseHost, String> {
    let _ = dotenvy::dotenv();
    let config = DatabaseConfig::from_env("SKILLS")
        .map_err(|error| format!("read skills database config failed: {error}"))?;
    require_authoritative_postgres_config(&config)?;
    let pool = create_pool_from_config(config)
        .await
        .map_err(|error| format!("create skills database pool failed: {error}"))?;
    bootstrap_skills_database(pool).await
}

fn require_authoritative_postgres_config(config: &DatabaseConfig) -> Result<(), String> {
    if config.engine == DatabaseEngine::Postgres {
        return Ok(());
    }
    Err(unsupported_database_engine(config.engine))
}

fn unsupported_database_engine(engine: DatabaseEngine) -> String {
    format!(
        "skills authoritative-server database requires PostgreSQL; configured engine is {}",
        engine
    )
}

fn resolve_app_root() -> PathBuf {
    std::env::var("SDKWORK_SKILLS_APP_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .canonicalize()
                .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authoritative_config_accepts_postgres() {
        let config = DatabaseConfig {
            engine: DatabaseEngine::Postgres,
            ..Default::default()
        };

        assert_eq!(require_authoritative_postgres_config(&config), Ok(()));
    }

    #[test]
    fn authoritative_config_rejects_non_postgres() {
        let config = DatabaseConfig {
            engine: DatabaseEngine::Sqlite,
            ..Default::default()
        };

        let error = require_authoritative_postgres_config(&config)
            .expect_err("non-PostgreSQL config must fail closed");
        assert_eq!(
            error,
            "skills authoritative-server database requires PostgreSQL; configured engine is sqlite"
        );
    }
}
