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
static ME_CSS: &str = include_str!("../static/me.css");

/// Strict document policy: same-origin script, styles and fetches only, no inline code, no framing.
pub const ME_CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; \
    connect-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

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

async fn me_css() -> Response {
    document(ME_CSS, "text/css; charset=utf-8")
}

pub(crate) fn router<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new()
        .route("/me", get(me_page))
        .route("/static/me.js", get(me_js))
        .route("/static/me.css", get(me_css))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn me_css_is_served_and_linked_under_strict_csp() {
        let response = me_css().await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get(header::CONTENT_TYPE),
            Some(&HeaderValue::from_static("text/css; charset=utf-8"))
        );
        let csp = response
            .headers()
            .get("content-security-policy")
            .and_then(|value| value.to_str().ok())
            .unwrap_or("");
        assert!(csp.contains("style-src 'self'"), "{csp}");
        assert!(!csp.contains("unsafe"), "{csp}");
        assert!(
            ME_HTML.contains(r#"<meta property="csp-nonce""#),
            "me.html must declare <meta property=\"csp-nonce\" for @ui-sdk CSSOM styles"
        );
        assert!(ME_HTML.contains(r#"/static/me.css"#));
        assert!(ME_HTML.contains(r#"/static/me.js"#));
        assert!(
            !ME_HTML.contains("<style"),
            "me.html must contain zero inline <style> tags"
        );
        assert!(
            !ME_HTML.contains("style=\""),
            "me.html must contain zero inline style attributes"
        );
        // Every <script tag in me.html must carry an external src= attribute.
        for chunk in ME_HTML.split("<script").skip(1) {
            let tag_end = chunk.find('>').unwrap_or(chunk.len());
            let open_tag = &chunk[..tag_end];
            assert!(
                open_tag.contains("src="),
                "inline <script> tag found in me.html: <script{open_tag}>"
            );
        }
    }
}
