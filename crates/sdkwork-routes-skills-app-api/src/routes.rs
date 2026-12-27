use std::sync::Arc;

use axum::{
    routing::{get, patch, post},
    Router,
};
use sdkwork_intelligence_skills_service::{SkillsRepository, SkillsService};

use crate::handlers::{
    create_installation, create_package, create_package_artifact, delete_package,
    list_owned_packages, list_package_artifacts, list_packages, list_skill_categories,
    list_skill_featured_shelves, list_skill_installations, list_skills, retrieve_package,
    retrieve_skill, update_installation, update_package, AppState,
};
use crate::paths;
use crate::upload::{download_package_artifact, upload_package};
use crate::{DenyExternalInstallationTargets, SkillInstallationTargetAuthorizer};

pub fn router<R>(state: AppState<R>) -> Router
where
    R: SkillsRepository + Clone + Send + Sync + 'static,
{
    Router::new()
        .route(paths::SKILLS, get(list_skills::<R>))
        .route(paths::SKILL, get(retrieve_skill::<R>))
        .route(
            paths::SKILL_PACKAGES,
            get(list_packages::<R>).post(create_package::<R>),
        )
        .route(paths::SKILL_PACKAGES_OWNED, get(list_owned_packages::<R>))
        .route(paths::SKILL_PACKAGE_UPLOAD, post(upload_package::<R>))
        .route(
            paths::SKILL_PACKAGE,
            get(retrieve_package::<R>)
                .patch(update_package::<R>)
                .delete(delete_package::<R>),
        )
        .route(
            paths::PACKAGE_ARTIFACTS,
            get(list_package_artifacts::<R>).post(create_package_artifact::<R>),
        )
        .route(
            paths::ARTIFACT_DOWNLOAD,
            get(download_package_artifact::<R>),
        )
        .route(paths::SKILL_CATEGORIES, get(list_skill_categories::<R>))
        .route(
            paths::SKILL_FEATURED_SHELVES,
            get(list_skill_featured_shelves::<R>),
        )
        .route(paths::PACKAGE_INSTALLATIONS, post(create_installation::<R>))
        .route(paths::SKILL_INSTALLATION, patch(update_installation::<R>))
        .route(
            paths::SKILL_INSTALLATIONS,
            get(list_skill_installations::<R>),
        )
        .with_state(state)
}

pub fn build_router_with_target_authorizer<R>(
    service: Arc<SkillsService<R>>,
    target_authorizer: Arc<dyn SkillInstallationTargetAuthorizer>,
) -> Router
where
    R: SkillsRepository + Clone + Send + Sync + 'static,
{
    router(AppState {
        service,
        target_authorizer,
        archive_store: Arc::new(sdkwork_routes_skills_common::SkillArchiveStore::from_env()),
    })
}

pub fn build_router<R>(service: Arc<SkillsService<R>>) -> Router
where
    R: SkillsRepository + Clone + Send + Sync + 'static,
{
    build_router_with_target_authorizer(service, Arc::new(DenyExternalInstallationTargets))
}
