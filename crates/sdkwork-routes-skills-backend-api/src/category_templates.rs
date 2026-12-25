//! Backend-admin handlers for the backend-maintained industry category
//! templates (`skillCategories.templates.list` / `.apply`).

use axum::extract::{Extension, Json, Path, State};
use axum::response::Response;
use sdkwork_intelligence_skills_service::SkillsRepository;
use sdkwork_routes_skills_common::{finish_api_json, item_data, ApiProblem};
use sdkwork_skills_contract::ApplyCategoryTemplateCommand;
use sdkwork_web_core::WebRequestContext;

use crate::handlers::BackendState;
use crate::SkillsBackendRequestContext;

pub(crate) async fn list_category_templates<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(_context): Extension<SkillsBackendRequestContext>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        Ok::<_, ApiProblem>(item_data(state.service.list_category_templates())),
    )
}

pub(crate) async fn apply_category_template<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path(template_code): Path<String>,
    Json(body): Json<ApplyCategoryTemplateCommand>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    let result = state
        .service
        .apply_category_template(
            context.tenant_id,
            context.organization_id,
            &template_code,
            body.locale.as_deref(),
        )
        .await
        .map(item_data)
        .map_err(ApiProblem::from);
    finish_api_json(&ctx, result)
}
