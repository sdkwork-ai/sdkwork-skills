mod handlers;
pub mod http_route_manifest;
mod mapper;
mod paths;
mod ports;
mod routes;
mod upload;
#[cfg(test)]
mod upload_tests;

pub use handlers::AppState;
pub use http_route_manifest::app_route_manifest;
pub use ports::{
    DenyExternalInstallationTargets, SkillInstallationTargetAuthorizer, SkillsAppRequestContext,
};
pub use routes::{build_router, build_router_with_target_authorizer, router};
pub use sdkwork_routes_skills_common::SkillArchiveStore;

use std::sync::Arc;

use axum::Router;
use sdkwork_intelligence_skills_service::{SkillsRepository, SkillsService};
use sdkwork_web_core::HttpRouteManifest;

pub fn gateway_route_manifest() -> HttpRouteManifest {
    app_route_manifest()
}

pub fn gateway_mount<R>(service: Arc<SkillsService<R>>) -> Router
where
    R: SkillsRepository + Clone + Send + Sync + 'static,
{
    build_router(service)
}

#[cfg(test)]
mod route_ownership_tests {
    use super::app_route_manifest;

    /// The platform featured surface is owned by `sdkwork-plugins` at
    /// `GET /app/v3/api/featured_shelves`. The Skills App API must keep its
    /// available consumer routes (`GET /app/v3/api/skills`) without claiming
    /// that shared path; a duplicate handler would be rejected by the
    /// composed gateway and a second route would fork route ownership.
    #[test]
    fn skills_app_keeps_its_catalog_route_and_not_the_shared_featured_route() {
        let manifest = app_route_manifest();
        assert!(manifest.match_route("GET", "/app/v3/api/skills").is_some());
        assert!(manifest
            .match_route("GET", "/app/v3/api/skills/featured_shelves")
            .is_some());
        assert!(manifest
            .match_route("GET", "/app/v3/api/featured_shelves")
            .is_none());
    }
}
