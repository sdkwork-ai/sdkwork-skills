use axum::{
    body::Body,
    http::{header, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use sdkwork_utils_rust::{
    SdkWorkApiResponse, SdkWorkProblemDetail, SdkWorkResourceData, SdkWorkResultCode,
};
use sdkwork_web_core::{problem_response, WebFrameworkError, WebRequestContext};
use serde::Serialize;

pub type ApiResult<T> = Result<T, ApiProblem>;

pub fn ok_json<T>(data: T) -> ApiResult<T> {
    Ok(data)
}

pub fn item_data<T>(item: T) -> SdkWorkResourceData<T> {
    SdkWorkResourceData { item }
}

fn success_response<T: Serialize>(
    ctx: &WebRequestContext,
    status: StatusCode,
    data: T,
) -> Result<Response, ApiProblem> {
    let trace_id = ctx.resolved_trace_id();
    let envelope = SdkWorkApiResponse::success(data, trace_id.clone());
    let mut response = (status, Json(envelope)).into_response();
    attach_trace_header(&mut response, &trace_id);
    Ok(response)
}

/// Copies the resolved trace id onto the response, including non-JSON responses
/// such as a raw archive download.
pub fn attach_trace_header(response: &mut Response, trace_id: &str) {
    if let Ok(value) = HeaderValue::from_str(trace_id) {
        response
            .headers_mut()
            .insert(HeaderName::from_static("x-sdkwork-trace-id"), value);
    }
}

/// Raw ZIP archive response for an uploaded skill artifact download.
pub fn archive_download_response(ctx: &WebRequestContext, bytes: Vec<u8>) -> Response {
    let content_length = bytes.len();
    let mut response = Response::new(Body::from(bytes));
    *response.status_mut() = StatusCode::OK;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/zip"),
    );
    if let Ok(value) = HeaderValue::from_str(&content_length.to_string()) {
        headers.insert(header::CONTENT_LENGTH, value);
    }
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment"),
    );
    attach_trace_header(&mut response, &ctx.resolved_trace_id());
    response
}

pub fn finish_api_json<T: Serialize>(ctx: &WebRequestContext, result: ApiResult<T>) -> Response {
    match result {
        Ok(data) => success_response(ctx, StatusCode::OK, data)
            .unwrap_or_else(|problem| problem.into_response_for(ctx)),
        Err(problem) => problem.into_response_for(ctx),
    }
}

pub fn finish_created_api_json<T: Serialize>(
    ctx: &WebRequestContext,
    result: ApiResult<T>,
) -> Response {
    match result {
        Ok(data) => success_response(ctx, StatusCode::CREATED, data)
            .unwrap_or_else(|problem| problem.into_response_for(ctx)),
        Err(problem) => problem.into_response_for(ctx),
    }
}

pub fn finish_no_content(ctx: &WebRequestContext, result: ApiResult<()>) -> Response {
    match result {
        Ok(()) => {
            let mut response = StatusCode::NO_CONTENT.into_response();
            attach_trace_header(&mut response, &ctx.resolved_trace_id());
            response
        }
        Err(problem) => problem.into_response_for(ctx),
    }
}

#[derive(Debug)]
pub struct ApiProblem {
    message: String,
    status: StatusCode,
    /// Platform result code rendered as the problem `code`.
    ///
    /// Most failures let the framework derive the code from the status; a
    /// pagination violation must carry `40003 INVALID_PARAMETER`
    /// (`PAGINATION_SPEC` §3), so it names the code explicitly.
    result_code: Option<SdkWorkResultCode>,
}

impl ApiProblem {
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            status: StatusCode::BAD_REQUEST,
            result_code: None,
        }
    }

    /// A rejected list parameter (`page`/`page_size` outside the declared
    /// range), rendered as `40003 INVALID_PARAMETER`.
    pub fn invalid_parameter(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            status: StatusCode::BAD_REQUEST,
            result_code: Some(SdkWorkResultCode::InvalidParameter),
        }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            status: StatusCode::NOT_FOUND,
            result_code: None,
        }
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            status: StatusCode::FORBIDDEN,
            result_code: None,
        }
    }

    /// Tenant mismatch: the verified tenant does not own the target row
    /// (`API_SPEC.md` §10.4 standard error mapping, `40303`).
    pub fn tenant_access_denied(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            status: StatusCode::FORBIDDEN,
            result_code: Some(SdkWorkResultCode::TenantAccessDenied),
        }
    }

    /// Organization mismatch or an operation bound to a non-zero organization
    /// requested from a TENANT login (`API_SPEC.md` §10.4, `40304`).
    pub fn organization_access_denied(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            status: StatusCode::FORBIDDEN,
            result_code: Some(SdkWorkResultCode::OrganizationAccessDenied),
        }
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            status: StatusCode::CONFLICT,
            result_code: None,
        }
    }

    pub fn internal_server_error(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            status: StatusCode::INTERNAL_SERVER_ERROR,
            result_code: None,
        }
    }

    fn framework_error(&self) -> WebFrameworkError {
        match self.status {
            StatusCode::BAD_REQUEST => WebFrameworkError::bad_request(self.message.clone()),
            StatusCode::FORBIDDEN => WebFrameworkError::forbidden(self.message.clone()),
            StatusCode::NOT_FOUND => WebFrameworkError::not_found(self.message.clone()),
            StatusCode::CONFLICT => WebFrameworkError::conflict(self.message.clone()),
            StatusCode::INTERNAL_SERVER_ERROR => {
                WebFrameworkError::internal_server_error(self.message.clone())
            }
            _ => WebFrameworkError::internal_server_error(self.message.clone()),
        }
    }

    pub fn into_response_for(self, ctx: &WebRequestContext) -> Response {
        if let Some(result_code) = self.result_code {
            let correlation = ctx.problem_correlation();
            let mut problem = SdkWorkProblemDetail::platform_enriched(
                result_code,
                self.message.clone(),
                correlation.resolved_trace_id().unwrap_or_default(),
                correlation.routing(),
            );
            problem.status = self.status.as_u16();
            if !self.message.trim().is_empty() {
                problem.detail = Some(self.message.clone());
            }
            let body = Json(serde_json::to_value(&problem).unwrap_or(serde_json::Value::Null));
            let mut response = (
                self.status,
                [(axum::http::header::CONTENT_TYPE, "application/problem+json")],
                body,
            )
                .into_response();
            attach_trace_header(
                &mut response,
                &correlation.resolved_trace_id().unwrap_or_default(),
            );
            return response;
        }
        problem_response(&self.framework_error(), ctx.problem_correlation())
    }
}

#[cfg(test)]
mod tests {
    use axum::body::to_bytes;
    use sdkwork_web_core::{ServerRequestId, WebApiSurface, WebAuthMode, WebTransportFacts};

    use super::*;

    fn test_context(method: &str) -> WebRequestContext {
        WebRequestContext {
            request_id: ServerRequestId("skills-response-test".to_owned()),
            api_surface: WebApiSurface::BackendApi,
            auth_mode: WebAuthMode::DualToken,
            principal: None,
            transport: WebTransportFacts {
                path: "/backend/v3/api/skill_packages".to_owned(),
                method: method.to_owned(),
                auth_token_present: true,
                access_token_present: true,
                api_key_present: false,
                ingress_token_present: false,
                oauth_bearer_present: false,
                agent_token_present: false,
            },
            locale: None,
            client_kind: None,
            operation: None,
            trace_id: Some("skills-trace-id".to_owned()),
            idempotency_key: None,
        }
    }

    #[tokio::test]
    async fn create_response_uses_201_and_sdkwork_envelope() {
        let context = test_context("POST");
        let response = finish_created_api_json(
            &context,
            ok_json(serde_json::json!({ "item": { "id": "101" } })),
        );

        assert_eq!(StatusCode::CREATED, response.status());
        assert_eq!(
            Some("skills-trace-id"),
            response
                .headers()
                .get("x-sdkwork-trace-id")
                .and_then(|value| value.to_str().ok())
        );
        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("create response body");
        let payload: serde_json::Value =
            serde_json::from_slice(&body).expect("create response JSON");
        assert_eq!(Some(0), payload["code"].as_i64());
        assert_eq!("101", payload["data"]["item"]["id"].as_str().unwrap());
        assert_eq!("skills-trace-id", payload["traceId"].as_str().unwrap());
    }

    /// `PAGINATION_SPEC` §3: a rejected list window must carry the platform
    /// `40003 INVALID_PARAMETER` code, not the generic validation code.
    #[tokio::test]
    async fn invalid_parameter_renders_the_40003_problem() {
        let context = test_context("GET");
        let response = ApiProblem::invalid_parameter(
            "page must be between 1 and 10000, page_size must be between 1 and 200",
        )
        .into_response_for(&context);

        assert_eq!(StatusCode::BAD_REQUEST, response.status());
        assert_eq!(
            Some("skills-trace-id"),
            response
                .headers()
                .get("x-sdkwork-trace-id")
                .and_then(|value| value.to_str().ok())
        );
        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("problem body");
        let payload: serde_json::Value =
            serde_json::from_slice(&body).expect("problem response JSON");
        assert_eq!(Some(40003), payload["code"].as_i64());
        assert_eq!(Some(400), payload["status"].as_u64());
        assert_eq!("errors.result.40003", payload["i18nKey"].as_str().unwrap());
        assert_eq!("skills-trace-id", payload["traceId"].as_str().unwrap());
    }

    #[tokio::test]
    async fn delete_response_uses_204_and_empty_body() {
        let context = test_context("DELETE");
        let response = finish_no_content(&context, ok_json(()));

        assert_eq!(StatusCode::NO_CONTENT, response.status());
        assert_eq!(
            Some("skills-trace-id"),
            response
                .headers()
                .get("x-sdkwork-trace-id")
                .and_then(|value| value.to_str().ok())
        );
        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("delete response body");
        assert!(body.is_empty());
    }

    #[tokio::test]
    async fn delete_error_remains_problem_json() {
        let context = test_context("DELETE");
        let response = finish_no_content(&context, Err(ApiProblem::not_found("package missing")));

        assert_eq!(StatusCode::NOT_FOUND, response.status());
        assert_eq!(
            Some("application/problem+json"),
            response
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
        );
        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("problem response body");
        let payload: serde_json::Value =
            serde_json::from_slice(&body).expect("problem response JSON");
        assert_eq!(404, payload["status"].as_u64().unwrap());
        assert_eq!(40401, payload["code"].as_i64().unwrap());
        assert_eq!("skills-trace-id", payload["traceId"].as_str().unwrap());
    }

    #[tokio::test]
    async fn organization_scope_errors_render_the_platform_40304_problem() {
        let context = test_context("GET");
        let response = ApiProblem::organization_access_denied(
            "skill category is inherited or outside the active organization scope",
        )
        .into_response_for(&context);

        assert_eq!(StatusCode::FORBIDDEN, response.status());
        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("problem body");
        let payload: serde_json::Value =
            serde_json::from_slice(&body).expect("problem response JSON");
        assert_eq!(Some(40304), payload["code"].as_i64());
        assert_eq!(Some(403), payload["status"].as_u64());
    }

    #[tokio::test]
    async fn tenant_scope_errors_render_the_platform_40303_problem() {
        let context = test_context("GET");
        let response = ApiProblem::tenant_access_denied("row belongs to another tenant")
            .into_response_for(&context);

        assert_eq!(StatusCode::FORBIDDEN, response.status());
        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("problem body");
        let payload: serde_json::Value =
            serde_json::from_slice(&body).expect("problem response JSON");
        assert_eq!(Some(40303), payload["code"].as_i64());
        assert_eq!(Some(403), payload["status"].as_u64());
    }
}
