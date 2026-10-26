//! The end-person `/me` document and its script, served by the API on the dedicated subject
//! host (`docs/plans/end-person-authentication.md` P2 review, M3). Serving it here rather than
//! from the shell keeps the `__Host-` session cookie's origin free of every shell page: no shell
//! process ever receives the cookie, and no shell-page script can ride the session.

use axum::{
    Router,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};

static ME_HTML: &str = include_str!("../static/me.html");
static ME_JS: &str = include_str!("../static/me.js");

/// Strict document policy: same-origin script and fetches only, no inline code, no framing.
pub const ME_CSP: &str = "default-src 'none'; script-src 'self'; connect-src 'self'; \
    base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

fn document(body: &'static str, content_type: &'static str) -> Response {
    let mut response = (StatusCode::OK, body).into_response();
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(
        header::HeaderName::from_static("content-security-policy"),
        HeaderValue::from_static(ME_CSP),
    );
    response
}

async fn me_page() -> Response {
    document(ME_HTML, "text/html; charset=utf-8")
}

async fn me_js() -> Response {
    document(ME_JS, "application/javascript; charset=utf-8")
}

pub(crate) fn router<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new()
        .route("/me", get(me_page))
        .route("/static/me.js", get(me_js))
}
