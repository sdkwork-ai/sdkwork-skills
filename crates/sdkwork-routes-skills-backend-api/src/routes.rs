use std::sync::Arc;

use axum::{
    routing::{get, put},
    Router,
};
use sdkwork_intelligence_skills_service::{SkillsRepository, SkillsService};

use sdkwork_routes_skills_common::SkillArchiveStore;

use crate::handlers::{
    create_package, create_package_artifact, create_skill_capability, create_skill_category,
    delete_featured_shelf, delete_package, delete_skill_category, download_package_artifact,
    get_visibility_policy, import_public_category, import_public_featured_shelf,
    import_public_skill, list_featured_shelves, list_package_artifacts, list_packages,
    list_public_market_categories, list_public_market_featured_shelves,
    list_public_market_skill_publications, list_public_market_skills, list_skill_capabilities,
    list_skill_categories, list_skills, move_skill_category, publish_public_skill,
    retrieve_capability, retrieve_category, retrieve_package, set_category_status_bulk,
    set_package_status_bulk, summarize_packages, unpublish_public_skill, update_package,
    update_package_artifact, update_skill_capability, update_skill_category,
    update_visibility_policy, upload_package_archive, upsert_featured_shelf, BackendState,
};
use crate::category_templates::{apply_category_template, list_category_templates};
use crate::data_templates::{apply_data_template, list_data_templates};
use crate::paths;

pub fn router<R>(state: BackendState<R>) -> Router
where
    R: SkillsRepository + Clone + Send + Sync + 'static,
{
    Router::new()
        .route(paths::SKILLS, get(list_skills::<R>))
        .route(paths::PUBLIC_SKILLS, get(list_public_market_skills::<R>))
        .route(
            paths::PUBLIC_SKILL_IMPORT,
            axum::routing::post(import_public_skill::<R>),
        )
        .route(
            paths::PUBLIC_SKILL_PUBLISH,
            axum::routing::post(publish_public_skill::<R>),
        )
        .route(
            paths::PUBLIC_SKILL_UNPUBLISH,
            axum::routing::post(unpublish_public_skill::<R>),
        )
        .route(
            paths::PUBLIC_SKILL_PUBLICATIONS,
            get(list_public_market_skill_publications::<R>),
        )
        .route(
            paths::SKILL_PACKAGES,
            get(list_packages::<R>).post(create_package::<R>),
        )
        .route(paths::SKILL_PACKAGES_SUMMARY, get(summarize_packages::<R>))
        .route(
            paths::SKILL_PACKAGES_BULK_STATUS,
            axum::routing::post(set_package_status_bulk::<R>),
        )
        .route(
            paths::SKILL_PACKAGES_UPLOAD_ARCHIVE,
            axum::routing::post(upload_package_archive::<R>),
        )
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
            paths::PACKAGE_ARTIFACT,
            axum::routing::patch(update_package_artifact::<R>),
        )
        .route(
            paths::PACKAGE_ARTIFACT_DOWNLOAD,
            get(download_package_artifact::<R>),
        )
        .route(
            paths::SKILL_CAPABILITIES,
            get(list_skill_capabilities::<R>).post(create_skill_capability::<R>),
        )
        .route(
            paths::SKILL_CAPABILITY,
            get(retrieve_capability::<R>).patch(update_skill_capability::<R>),
        )
        .route(
            paths::SKILL_CATEGORIES,
            get(list_skill_categories::<R>).post(create_skill_category::<R>),
        )
        .route(
            paths::PUBLIC_SKILL_CATEGORIES,
            get(list_public_market_categories::<R>),
        )
        .route(
            paths::PUBLIC_SKILL_CATEGORY_IMPORT,
            axum::routing::post(import_public_category::<R>),
        )
        .route(
            paths::SKILL_CATEGORY_TEMPLATES,
            get(list_category_templates::<R>),
        )
        .route(
            paths::SKILL_CATEGORY_TEMPLATE_APPLY,
            axum::routing::post(apply_category_template::<R>),
        )
        .route(
            paths::SKILL_DATA_TEMPLATES,
            get(list_data_templates::<R>),
        )
        .route(
            paths::SKILL_DATA_TEMPLATE_APPLY,
            axum::routing::post(apply_data_template::<R>),
        )
        .route(
            paths::SKILL_CATEGORIES_BULK_STATUS,
            axum::routing::post(set_category_status_bulk::<R>),
        )
        .route(
            paths::SKILL_CATEGORY,
            get(retrieve_category::<R>)
                .patch(update_skill_category::<R>)
                .delete(delete_skill_category::<R>),
        )
        .route(
            paths::SKILL_CATEGORY_MOVE,
            axum::routing::post(move_skill_category::<R>),
        )
        .route(
            paths::VISIBILITY_POLICY,
            get(get_visibility_policy::<R>).put(update_visibility_policy::<R>),
        )
        .route(paths::FEATURED_SHELVES, get(list_featured_shelves::<R>))
        .route(
            paths::PUBLIC_FEATURED_SHELVES,
            get(list_public_market_featured_shelves::<R>),
        )
        .route(
            paths::PUBLIC_FEATURED_SHELF_IMPORT,
            axum::routing::post(import_public_featured_shelf::<R>),
        )
        .route(
            paths::FEATURED_SHELF,
            put(upsert_featured_shelf::<R>).delete(delete_featured_shelf::<R>),
        )
        .with_state(state)
}

pub fn build_router<R>(service: Arc<SkillsService<R>>) -> Router
where
    R: SkillsRepository + Clone + Send + Sync + 'static,
{
    router(BackendState {
        service,
        archive_store: Arc::new(SkillArchiveStore::from_env()),
    })
}
