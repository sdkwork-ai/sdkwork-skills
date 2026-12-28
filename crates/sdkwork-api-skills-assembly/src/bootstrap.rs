//! Host-neutral API composition for sdkwork-skills.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use crate::{skills_api_route_manifest, SkillsDomainContextInjector};
use axum::Router;
use sdkwork_database_sqlx::DatabasePool;
use sdkwork_intelligence_skills_repository_sqlx::{
    snapshot_window_rows_from_env, SkillCatalogLoader, SkillCatalogSnapshot, SqlxSkillsRepository,
};
use sdkwork_intelligence_skills_service::SkillsService;
use sdkwork_routes_skills_app_api::{
    DenyExternalInstallationTargets, SkillInstallationTargetAuthorizer,
};
use sdkwork_skills_database_host::SkillsDatabaseHost;
pub use sdkwork_web_bootstrap::ApiAssemblyContribution;
use sdkwork_web_bootstrap::{
    describe_catalog_state, CatalogCache, CatalogRefreshConfig, CatalogRefresher, ReadinessCheck,
    ReadinessFuture, WebModule,
};

pub type ApiAssembly = ApiAssemblyContribution;

/// Environment prefix of `SDKWORK_SKILLS_CATALOG_REFRESH_SECONDS`.
const CATALOG_REFRESH_ENV_PREFIX: &str = "SDKWORK_SKILLS";
/// Snapshot refresh interval when the environment does not set one. The probe
/// is one primary-key read of the catalog revision per tick, so a one-minute
/// cadence bounds cross-process staleness after an admin status flip without
/// measurable database cost; the in-process dirty flag still refreshes the
/// owning process immediately.
const CATALOG_REFRESH_DEFAULT_SECONDS: u64 = 60;
/// Separate, slower cadence of the `skills_catalog_card` rebuild.
///
/// `REFRESH MATERIALIZED VIEW CONCURRENTLY` measured 148.2 s, so it must never
/// run on the snapshot tick; an hourly view rebuild is enough for the
/// catalog-sync cadence.
const CATALOG_CARD_REFRESH_ENV: &str = "SDKWORK_SKILLS_CATALOG_CARD_REFRESH_SECONDS";
const CATALOG_CARD_REFRESH_DEFAULT_SECONDS: u64 = 3_600;

#[derive(Clone)]
struct SkillsReadiness {
    database_host: Arc<SkillsDatabaseHost>,
}

impl SkillsReadiness {
    fn new(database_host: Arc<SkillsDatabaseHost>) -> Self {
        Self { database_host }
    }

    async fn check_dependencies(&self) -> Result<(), String> {
        if !self.database_host.node_lease().is_healthy() {
            return Err("skills Snowflake node lease is unhealthy".to_string());
        }
        let connected = self
            .database_host
            .pool()
            .test_connection()
            .await
            .map_err(|error| format!("skills database readiness check failed: {error}"))?;
        if connected {
            Ok(())
        } else {
            Err("skills database readiness query returned no row".to_string())
        }
    }
}

impl ReadinessCheck for SkillsReadiness {
    fn check(&self) -> ReadinessFuture<'_> {
        Box::pin(self.check_dependencies())
    }
}

pub async fn assemble_app_surface_router(
    service: Arc<SkillsService<SqlxSkillsRepository>>,
) -> Router {
    sdkwork_routes_skills_app_api::build_router(service)
}

pub async fn assemble_app_surface_router_with_target_authorizer(
    service: Arc<SkillsService<SqlxSkillsRepository>>,
    target_authorizer: Arc<dyn SkillInstallationTargetAuthorizer>,
) -> Router {
    sdkwork_routes_skills_app_api::build_router_with_target_authorizer(service, target_authorizer)
}

pub async fn assemble_backend_surface_router(
    service: Arc<SkillsService<SqlxSkillsRepository>>,
) -> Router {
    sdkwork_routes_skills_backend_api::build_router(service)
}

pub async fn assemble_api_router(
    service: Arc<SkillsService<SqlxSkillsRepository>>,
    database_host: Arc<SkillsDatabaseHost>,
) -> Result<ApiAssembly, String> {
    let app_router = assemble_app_surface_router(service.clone()).await;
    let backend_router = assemble_backend_surface_router(service).await;
    let route_manifest = skills_api_route_manifest();
    ApiAssemblyContribution::from_manifest(
        "sdkwork-skills",
        "SDKWork Skills API",
        Router::new().merge(app_router).merge(backend_router),
        route_manifest,
        vec![Arc::new(SkillsDomainContextInjector)],
        Arc::new(SkillsReadiness::new(database_host)),
    )
}

pub async fn assemble_api_router_from_env() -> Result<ApiAssembly, String> {
    let (service, database_host) = bootstrap_owner_runtime_from_env().await?;
    assemble_api_router(service, database_host).await
}

pub async fn assemble_api_router_with_pool(pool: DatabasePool) -> Result<ApiAssembly, String> {
    let (service, database_host) = bootstrap_owner_runtime_with_pool(pool).await?;
    assemble_api_router(service, database_host).await
}

/// Runs the Skills-owned database lifecycle without constructing HTTP routes.
pub async fn bootstrap_database_from_env() -> Result<(), String> {
    sdkwork_skills_database_host::bootstrap_skills_database_from_env()
        .await
        .map(|_| ())
}

/// Builds the Skills App API from the canonical owner repository and database lifecycle.
/// App-api surface route manifest owned by the Skills dependency assembly.
pub fn app_api_route_manifest() -> sdkwork_web_core::HttpRouteManifest {
    sdkwork_routes_skills_app_api::app_route_manifest()
}

pub async fn assemble_app_api_contribution() -> Result<ApiAssemblyContribution, String> {
    assemble_app_api_contribution_with_target_authorizer(Arc::new(DenyExternalInstallationTargets))
        .await
}

pub async fn assemble_app_api_contribution_with_pool(
    pool: DatabasePool,
) -> Result<ApiAssemblyContribution, String> {
    let (service, database_host) = bootstrap_owner_runtime_with_pool(pool).await?;
    let route_manifest = sdkwork_routes_skills_app_api::app_route_manifest();
    let router = assemble_app_surface_router_with_target_authorizer(
        service,
        Arc::new(DenyExternalInstallationTargets),
    )
    .await;
    ApiAssemblyContribution::from_manifest(
        "sdkwork-skills",
        "SDKWork Skills App API",
        router,
        route_manifest,
        vec![Arc::new(SkillsDomainContextInjector)],
        Arc::new(SkillsReadiness::new(database_host)),
    )
}

/// Builds the Skills App API with a composing owner's Project/Agent scope authorizer.
///
/// Skills never imports Agents. The selected gateway supplies this port when
/// Project or Agent installation targets are enabled for that runtime profile.
pub async fn assemble_app_api_contribution_with_target_authorizer(
    target_authorizer: Arc<dyn SkillInstallationTargetAuthorizer>,
) -> Result<ApiAssemblyContribution, String> {
    let (service, database_host) = bootstrap_owner_runtime_from_env().await?;
    let route_manifest = sdkwork_routes_skills_app_api::app_route_manifest();
    let router =
        assemble_app_surface_router_with_target_authorizer(service, target_authorizer).await;
    ApiAssemblyContribution::from_manifest(
        "sdkwork-skills",
        "SDKWork Skills App API",
        router,
        route_manifest,
        vec![Arc::new(SkillsDomainContextInjector)],
        Arc::new(SkillsReadiness::new(database_host)),
    )
}

/// Builds the Skills Backend API as a composing-owner contribution.
pub async fn assemble_backend_api_contribution() -> Result<ApiAssemblyContribution, String> {
    let (service, database_host) = bootstrap_owner_runtime_from_env().await?;
    let route_manifest = sdkwork_routes_skills_backend_api::backend_route_manifest();
    let router = assemble_backend_surface_router(service).await;
    ApiAssemblyContribution::from_manifest(
        "sdkwork-skills",
        "SDKWork Skills Backend API",
        router,
        route_manifest,
        vec![Arc::new(SkillsDomainContextInjector)],
        Arc::new(SkillsReadiness::new(database_host)),
    )
}

async fn bootstrap_owner_runtime_from_env() -> Result<
    (
        Arc<SkillsService<SqlxSkillsRepository>>,
        Arc<SkillsDatabaseHost>,
    ),
    String,
> {
    let database_host =
        Arc::new(sdkwork_skills_database_host::bootstrap_skills_database_from_env().await?);
    let cache = skill_catalog_cache();
    let repository = SqlxSkillsRepository::new(
        database_host.postgres_pool().clone(),
        database_host.id_generator().clone(),
    )
    .with_catalog_cache(cache.clone());
    let service = Arc::new(SkillsService::new(repository));
    start_catalog_refresher(cache, database_host.postgres_pool().clone()).await;
    Ok((service, database_host))
}

async fn bootstrap_owner_runtime_with_pool(
    pool: DatabasePool,
) -> Result<
    (
        Arc<SkillsService<SqlxSkillsRepository>>,
        Arc<SkillsDatabaseHost>,
    ),
    String,
> {
    let database_host =
        Arc::new(sdkwork_skills_database_host::bootstrap_skills_database(pool).await?);
    let cache = skill_catalog_cache();
    let repository = SqlxSkillsRepository::new(
        database_host.postgres_pool().clone(),
        database_host.id_generator().clone(),
    )
    .with_catalog_cache(cache.clone());
    start_catalog_refresher(cache, database_host.postgres_pool().clone()).await;
    Ok((Arc::new(SkillsService::new(repository)), database_host))
}

/// The process catalog snapshot, before its first fill.
///
/// Every composed surface in the process shares one cache and one refresher;
/// otherwise each assembly call spawns another hourly materialized-view
/// rebuild that locks the same `skill_catalog_card` view.
fn skill_catalog_cache() -> Arc<CatalogCache<SkillCatalogSnapshot>> {
    static CACHE: OnceLock<Arc<CatalogCache<SkillCatalogSnapshot>>> = OnceLock::new();
    CACHE
        .get_or_init(|| Arc::new(CatalogCache::new("skills")))
        .clone()
}

static CATALOG_REFRESHER_STARTED: AtomicBool = AtomicBool::new(false);
static CATALOG_CARD_REFRESHER_STARTED: AtomicBool = AtomicBool::new(false);

/// The tenant the marketplace catalog snapshot belongs to.
///
/// A single-tenant-per-process deployment serves one snapshot; a request for
/// another tenant keeps the read-model statement, which is why the snapshot is
/// bounded to one tenant instead of a per-tenant map.
fn resolve_catalog_tenant_id() -> u64 {
    std::env::var("SDKWORK_SKILLS_TENANT_ID")
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .unwrap_or(100_001)
}

/// Warm the snapshot, start the refresh timer, and start the slower view rebuild.
///
/// The assembler returns an `ApiAssemblyContribution` without a lifecycle hook,
/// so the refresher starts here, after the pool exists and before any router is
/// handed to the host. `start` warms the cache first; the timer task it spawns
/// only holds a `Weak` reference to the refresher, so the strong reference is
/// parked in a task that lives as long as the process runtime.
///
/// In-process catalog writes mark the cache dirty, the catalog-sync loader bumps
/// the read-state revision after its mirror commit, and a rebuilt card view marks
/// it dirty again. Both background tasks are skipped when the interval is `0`.
async fn start_catalog_refresher(
    cache: Arc<CatalogCache<SkillCatalogSnapshot>>,
    pool: sqlx::PgPool,
) {
    if CATALOG_REFRESHER_STARTED.swap(true, Ordering::SeqCst) {
        tracing::debug!(
            target: "sdkwork.api.skills",
            "skills catalog refresher already started in this process"
        );
        return;
    }
    let tenant_id = resolve_catalog_tenant_id();
    let config =
        CatalogRefreshConfig::from_env(CATALOG_REFRESH_ENV_PREFIX, CATALOG_REFRESH_DEFAULT_SECONDS);
    // Pin only the head of the ranking: the catalog holds hundreds of thousands
    // of cards, and a page past the head is one indexed range read.
    let loader = Arc::new(
        SkillCatalogLoader::new(pool.clone(), tenant_id)
            .with_window_rows(snapshot_window_rows_from_env(CATALOG_REFRESH_ENV_PREFIX)),
    );
    let refresher = Arc::new(CatalogRefresher::new(cache.clone(), loader, config.clone()));
    refresher.start().await;
    tracing::info!(
        target: "sdkwork.api.skills",
        tenant_id,
        "{}",
        describe_catalog_state(cache.as_ref(), config.interval)
    );
    tokio::spawn(async move {
        let _refresher = refresher;
        std::future::pending::<()>().await;
    });
    if config.enabled() {
        spawn_catalog_card_refresher(pool, cache);
    }
}

/// Rebuild the materialized card read model on its own slower cadence.
///
/// The snapshot is a copy of the view, so a rebuilt view marks the cache dirty
/// and the refresher republishes it immediately instead of waiting for the next
/// tick. A failed rebuild keeps the current view and the current snapshot.
fn spawn_catalog_card_refresher(
    pool: sqlx::PgPool,
    cache: Arc<CatalogCache<SkillCatalogSnapshot>>,
) {
    if CATALOG_CARD_REFRESHER_STARTED.swap(true, Ordering::SeqCst) {
        tracing::debug!(
            target: "sdkwork.api.skills",
            "skills catalog card refresher already started in this process"
        );
        return;
    }
    let seconds = std::env::var(CATALOG_CARD_REFRESH_ENV)
        .ok()
        .and_then(|raw| raw.trim().parse::<u64>().ok())
        .unwrap_or(CATALOG_CARD_REFRESH_DEFAULT_SECONDS);
    if seconds == 0 {
        tracing::info!(
            target: "sdkwork.api.skills",
            "skills catalog card read-model refresh disabled by configuration"
        );
        return;
    }
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(seconds));
        // The first tick fires immediately; consume it so the rebuild runs
        // after one full period instead of blocking the boot path.
        ticker.tick().await;
        loop {
            ticker.tick().await;
            match sdkwork_intelligence_skills_repository_sqlx::try_refresh_catalog_card(&pool).await
            {
                Ok(Some((elapsed_ms, row_count))) => {
                    tracing::info!(
                        target: "sdkwork.api.skills",
                        elapsed_ms,
                        row_count,
                        "refreshed the skills catalog card read model"
                    );
                    // The snapshot holds view rows, so a rebuilt view is a new
                    // catalog even when the state revision did not move.
                    cache.mark_dirty();
                }
                Ok(None) => {
                    tracing::debug!(
                        target: "sdkwork.api.skills",
                        "skills catalog card refresh skipped; another refresher holds the advisory lock"
                    );
                }
                Err(error) => {
                    tracing::warn!(
                        target: "sdkwork.api.skills",
                        error = %error,
                        "refreshing the skills catalog card read model failed; keeping the current view and snapshot"
                    );
                }
            }
        }
    });
}

/// Canonical Web Module definition for this application
/// (API_ASSEMBLY_SPEC §4.1.1): the complete HTTP surface — every route,
/// manifest, and OpenAPI document of this owner — as one installable module.
pub async fn web_module() -> Result<WebModule, String> {
    Ok(WebModule::from_contribution(
        assemble_api_router_from_env().await?,
    ))
}

/// Same as [`web_module`] but composed on a process-shared database pool
/// (platform gateways, API_ASSEMBLY_SPEC §4.1.1).
pub async fn web_module_with_pool(pool: DatabasePool) -> Result<WebModule, String> {
    Ok(WebModule::from_contribution(
        assemble_api_router_with_pool(pool).await?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdkwork_web_contract::{route_inventory_from_openapi, route_inventory_from_routes};
    use sdkwork_web_core::HttpRouteManifest;

    #[test]
    fn app_api_manifest_openapi_and_auth_inventories_match() {
        let manifest = sdkwork_routes_skills_app_api::app_route_manifest();
        let openapi = sdkwork_web_contract::build_openapi_document(
            "SDKWork Skills App API",
            manifest.routes(),
        );
        assert_eq!(
            route_inventory_from_routes(manifest.routes()),
            route_inventory_from_openapi(&openapi).expect("valid Skills App API OpenAPI inventory")
        );
        assert_permission_catalog_matches(&manifest);
    }

    #[test]
    fn combined_manifest_openapi_and_auth_inventories_match() {
        let manifest = skills_api_route_manifest();
        let openapi =
            sdkwork_web_contract::build_openapi_document("SDKWork Skills API", manifest.routes());
        assert_eq!(
            route_inventory_from_routes(manifest.routes()),
            route_inventory_from_openapi(&openapi)
                .expect("valid combined Skills OpenAPI inventory")
        );
        assert_permission_catalog_matches(&manifest);
    }

    fn assert_permission_catalog_matches(manifest: &HttpRouteManifest) {
        let mut expected = manifest
            .routes()
            .iter()
            .flat_map(|route| {
                route
                    .required_permission
                    .into_iter()
                    .chain(route.alternate_permissions.into_iter().flatten().copied())
            })
            .collect::<Vec<_>>();
        expected.sort_unstable();
        expected.dedup();
        assert_eq!(
            expected,
            sdkwork_web_bootstrap::permission_catalog(manifest.routes())
        );
    }
}
