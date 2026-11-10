//! Mock-upstream helpers shared by the shell's integration tests.

use axum::{
    Json,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};

/// An upstream refusal as the API sends it: `application/problem+json` with every field the
/// contract requires (`type`, `title`, `status`, `code`, `detail`, `request_id`). `status` is
/// the HTTP status the mock answers with, which a test may deliberately set to something other
/// than the code's canonical status.
pub fn problem(status: StatusCode, code: &str, detail: &str) -> Response {
    let mut response = (
        status,
        Json(serde_json::json!({
            "type": "about:blank",
            "title": status.canonical_reason().unwrap_or("Request refused"),
            "status": status.as_u16(),
            "code": code,
            "detail": detail,
            "request_id": "rqh-0000000000000001",
        })),
    )
        .into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/problem+json"),
    );
    response
}
