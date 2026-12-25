//! Backend-admin handlers for the backend-maintained industry data templates
//! (`skillPackages.templates.retrieve` / `.apply`).

use axum::extract::{Extension, Json, Path, State};
use axum::response::Response;
use sdkwork_intelligence_skills_service::SkillsRepository;
use sdkwork_routes_skills_common::{finish_api_json, item_data, ApiProblem};
use sdkwork_skills_contract::ApplyDataTemplateCommand;
use sdkwork_web_core::WebRequestContext;

use crate::handlers::BackendState;
use crate::SkillsBackendRequestContext;

pub(crate) async fn list_data_templates<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(_context): Extension<SkillsBackendRequestContext>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        Ok::<_, ApiProblem>(item_data(state.service.list_data_templates())),
    )
}

pub(crate) async fn apply_data_template<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    Extension(context): Extension<SkillsBackendRequestContext>,
    Path(template_code): Path<String>,
    Json(body): Json<ApplyDataTemplateCommand>,
) -> Response
where
    R: SkillsRepository + Send + Sync,
{
    let result = state
        .service
        .apply_data_template(
            context.tenant_id,
            context.organization_id,
            context.operator_id,
            &template_code,
            body.locale.as_deref(),
        )
        .await
        .map(item_data)
        .map_err(ApiProblem::from);
    finish_api_json(&ctx, result)
}
