use axum::Router;
use axum::extract::{DefaultBodyLimit, Request};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;

/// Maximum request body size (1 MB) - prevents OOM from large payloads
const MAX_REQUEST_SIZE: usize = 1024 * 1024;

use super::AppState;
use super::handlers::{cluster, dag, metrics_history, miners, nodes, services, txgen};
use super::ws;

/// Create the main API router
pub fn create_router(state: AppState, static_dir: PathBuf) -> Router {
    let allow_mutations = state.config.mutations_enabled();
    let cors = cors_layer(&state.config.cors_allowed_origins);
    let origins = Arc::new(OriginPolicy::new(&state.config.cors_allowed_origins));

    // API routes
    let api = Router::new()
        // Cluster
        .route("/cluster", get(cluster::get_cluster))
        // Nodes
        .route("/nodes", get(nodes::list_nodes))
        .route("/nodes", post(nodes::create_node))
        .route("/nodes/{id}", get(nodes::get_node))
        .route("/nodes/{id}", delete(nodes::delete_node))
        .route("/nodes/{id}/start", post(nodes::start_node))
        .route("/nodes/{id}/stop", post(nodes::stop_node))
        .route("/nodes/{id}/restart", post(nodes::restart_node))
        // Miners
        .route("/miners", get(miners::list_miners))
        .route("/miners", post(miners::create_miner))
        .route("/miners/{id}", get(miners::get_miner))
        .route("/miners/{id}", delete(miners::delete_miner))
        .route("/miners/{id}/start", post(miners::start_miner))
        .route("/miners/{id}/stop", post(miners::stop_miner))
        // TxGen
        .route("/txgen/status", get(txgen::get_status))
        .route("/txgen/start", post(txgen::start_txgen))
        .route("/txgen/stop", post(txgen::stop_txgen))
        // DAG
        .route("/nodes/{id}/dag", get(dag::get_dag_info))
        .route("/nodes/{id}/dag/blocks", get(dag::get_blocks))
        .route("/nodes/{id}/dag/blocks/{hash}", get(dag::get_block))
        // Metrics History
        .route("/metrics/history", get(metrics_history::get_aggregate_history))
        .route("/metrics/history/nodes/{id}", get(metrics_history::get_node_history))
        .route("/metrics/history/miners/{id}", get(metrics_history::get_miner_history))
        // Services API readiness, proxied read-only
        .route("/services/ready", get(services::get_ready));

    // WebSocket routes
    let ws_routes = Router::new()
        .route("/events", get(ws::events::handler))
        .route("/logs", get(ws::logs::handler))
        .route("/dag", get(ws::dag::handler));

    // Static files for Flutter web
    let static_service = ServeDir::new(static_dir);

    let router = Router::new()
        .nest("/api/v1", api)
        .nest("/ws", ws_routes)
        .fallback_service(static_service)
        .layer(DefaultBodyLimit::max(MAX_REQUEST_SIZE))
        .layer(middleware::from_fn(move |req: Request, next: Next| watch_only_guard(allow_mutations, req, next)))
        .layer(middleware::from_fn(move |req: Request, next: Next| origin_guard(origins.clone(), req, next)));
    let router = match cors {
        Some(cors) => router.layer(cors),
        None => router,
    };
    router.layer(TraceLayer::new_for_http()).with_state(state)
}

/// Watch-only mode: unless ALLOW_MUTATIONS is set, only read requests (GET/HEAD/OPTIONS) reach the handlers.
async fn watch_only_guard(allow_mutations: bool, req: Request, next: Next) -> Response {
    if allow_mutations || matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS) {
        return next.run(req).await;
    }
    (StatusCode::FORBIDDEN, "controller is watch-only (set ALLOW_MUTATIONS=true to allow changes)").into_response()
}

/// Browser origins allowed to open the WebSockets and to send mutating requests.
///
/// CORS does not apply to WebSocket handshakes (and a simple cross-site POST needs no preflight), so the browser's
/// `Origin` header is checked here against the same list as CORS (`CORS_ALLOWED_ORIGINS`). The UI served by this
/// controller is same-origin: `Origin` equals `http://` + `Host`, accepted only for a loopback `Host` (127.0.0.1,
/// localhost, [::1]) so a DNS-rebound name is not same-origin. A request without `Origin` is not from a browser page
/// (browsers always send it on WebSocket handshakes and cross-origin POSTs): curl, websocat or the desktop app are
/// allowed, like any local process that can already reach the loopback port.
pub struct OriginPolicy {
    allowed: Vec<String>,
}

impl OriginPolicy {
    pub fn new(origins: &str) -> Self {
        let allowed =
            origins.split(',').map(|o| o.trim().trim_end_matches('/')).filter(|o| !o.is_empty() && *o != "*").map(str::to_string);
        Self { allowed: allowed.collect() }
    }

    pub fn allows(&self, origin: Option<&str>, host: Option<&str>) -> bool {
        let Some(origin) = origin else { return true };
        if self.allowed.iter().any(|o| o == origin) {
            return true;
        }
        let Some(host) = host else { return false };
        origin.strip_prefix("http://") == Some(host) && is_loopback_host(host)
    }
}

/// `host[:port]` names the loopback interface.
fn is_loopback_host(host: &str) -> bool {
    let name = match host.rsplit_once(':') {
        Some((name, port)) if !name.is_empty() && !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => host,
    };
    matches!(name, "127.0.0.1" | "localhost" | "[::1]")
}

/// Applies [`OriginPolicy`] to WebSocket upgrades and to every non-read request; plain reads are left to CORS.
async fn origin_guard(policy: Arc<OriginPolicy>, req: Request, next: Next) -> Response {
    let websocket =
        req.headers().get(header::UPGRADE).and_then(|v| v.to_str().ok()).is_some_and(|v| v.eq_ignore_ascii_case("websocket"));
    let read = matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    if websocket || !read {
        let header = |name| req.headers().get(name).and_then(|v: &HeaderValue| v.to_str().ok());
        if !policy.allows(header(header::ORIGIN), header(header::HOST)) {
            return (StatusCode::FORBIDDEN, "origin not allowed (add it to CORS_ALLOWED_ORIGINS)").into_response();
        }
    }
    next.run(req).await
}

/// CORS only for the listed origins; `None` (no CORS headers at all) when the list is empty. Never `*`.
fn cors_layer(origins: &str) -> Option<CorsLayer> {
    let origins: Vec<HeaderValue> = origins
        .split(',')
        .map(str::trim)
        .filter(|o| !o.is_empty() && *o != "*")
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();
    if origins.is_empty() {
        return None;
    }
    Some(
        CorsLayer::new()
            .allow_origin(AllowOrigin::list(origins))
            .allow_methods([Method::GET, Method::POST, Method::DELETE, Method::OPTIONS])
            .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION, header::ACCEPT]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use tower::ServiceExt;

    fn app(allow_mutations: bool, origins: &str) -> Router {
        let policy = Arc::new(OriginPolicy::new(origins));
        let router = Router::new()
            .route("/x", get(|| async { "read" }).post(|| async { "write" }).delete(|| async { "gone" }))
            .layer(middleware::from_fn(move |req: Request, next: Next| watch_only_guard(allow_mutations, req, next)))
            .layer(middleware::from_fn(move |req: Request, next: Next| origin_guard(policy.clone(), req, next)));
        match cors_layer(origins) {
            Some(cors) => router.layer(cors),
            None => router,
        }
    }

    async fn call(router: Router, method: Method, origin: Option<&str>) -> Response {
        let mut req = Request::builder().method(method).uri("/x");
        if let Some(origin) = origin {
            req = req.header(header::ORIGIN, origin);
        }
        router.oneshot(req.body(Body::empty()).unwrap()).await.unwrap()
    }

    #[tokio::test]
    async fn watch_only_rejects_mutations_by_default() {
        assert_eq!(call(app(false, ""), Method::GET, None).await.status(), StatusCode::OK);
        assert_eq!(call(app(false, ""), Method::POST, None).await.status(), StatusCode::FORBIDDEN);
        assert_eq!(call(app(false, ""), Method::DELETE, None).await.status(), StatusCode::FORBIDDEN);
        assert_eq!(call(app(true, ""), Method::POST, None).await.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn cors_is_off_by_default_and_never_a_wildcard() {
        let res = call(app(false, ""), Method::GET, Some("http://evil.example")).await;
        assert!(res.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN).is_none());
        let res = call(app(false, "*"), Method::GET, Some("http://evil.example")).await;
        assert!(res.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN).is_none());

        let listed = "http://127.0.0.1:3000, http://localhost:3000";
        let res = call(app(false, listed), Method::GET, Some("http://localhost:3000")).await;
        assert_eq!(res.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN).unwrap(), "http://localhost:3000");
        let res = call(app(false, listed), Method::GET, Some("http://evil.example")).await;
        assert!(res.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN).is_none());
    }

    /// A WebSocket handshake to `/x` with the given Origin and Host (the guard runs before the handler).
    async fn ws(router: Router, origin: Option<&str>, host: &str) -> StatusCode {
        let mut req = Request::builder()
            .uri("/x")
            .header(header::HOST, host)
            .header(header::UPGRADE, "websocket")
            .header(header::CONNECTION, "upgrade");
        if let Some(origin) = origin {
            req = req.header(header::ORIGIN, origin);
        }
        router.oneshot(req.body(Body::empty()).unwrap()).await.unwrap().status()
    }

    #[tokio::test]
    async fn websocket_origin_follows_the_cors_list_and_same_origin() {
        let listed = "http://127.0.0.1:3090";
        // same-origin UI served by the controller, on a loopback host
        assert_eq!(ws(app(false, ""), Some("http://127.0.0.1:8090"), "127.0.0.1:8090").await, StatusCode::OK);
        assert_eq!(ws(app(false, ""), Some("http://localhost:8090"), "localhost:8090").await, StatusCode::OK);
        assert_eq!(ws(app(false, ""), Some("http://[::1]:8090"), "[::1]:8090").await, StatusCode::OK);
        // listed dev-server origin
        assert_eq!(ws(app(false, listed), Some(listed), "127.0.0.1:8090").await, StatusCode::OK);
        // no Origin: not a browser page
        assert_eq!(ws(app(false, ""), None, "127.0.0.1:8090").await, StatusCode::OK);
        // foreign origins
        assert_eq!(ws(app(false, listed), Some("http://evil.example"), "127.0.0.1:8090").await, StatusCode::FORBIDDEN);
        assert_eq!(ws(app(false, ""), Some("http://127.0.0.1:3090"), "127.0.0.1:8090").await, StatusCode::FORBIDDEN);
        assert_eq!(ws(app(false, "*"), Some("http://evil.example"), "127.0.0.1:8090").await, StatusCode::FORBIDDEN);
        assert_eq!(ws(app(false, ""), Some("null"), "127.0.0.1:8090").await, StatusCode::FORBIDDEN);
        // DNS rebinding: same-origin by name, but not a loopback Host
        assert_eq!(ws(app(false, ""), Some("http://evil.example:8090"), "evil.example:8090").await, StatusCode::FORBIDDEN);
        assert_eq!(ws(app(false, ""), Some("https://127.0.0.1:8090"), "127.0.0.1:8090").await, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn mutations_check_origin_but_plain_reads_do_not() {
        let mut req = Request::builder().method(Method::POST).uri("/x").header(header::ORIGIN, "http://evil.example");
        req = req.header(header::HOST, "127.0.0.1:8090");
        let res = app(true, "").oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        assert_eq!(call(app(true, ""), Method::POST, None).await.status(), StatusCode::OK);
        // a cross-origin GET still runs; without a CORS header the browser cannot read the answer
        let res = call(app(false, ""), Method::GET, Some("http://evil.example")).await;
        assert_eq!(res.status(), StatusCode::OK);
        assert!(res.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN).is_none());
    }

    #[test]
    fn loopback_hosts() {
        for host in ["127.0.0.1:8090", "localhost:8090", "[::1]:8090", "127.0.0.1", "localhost"] {
            assert!(is_loopback_host(host), "{host}");
        }
        for host in ["evil.example:8090", "127.0.0.1.evil.example", "localhost.evil:8090", "10.0.0.1:8090", ""] {
            assert!(!is_loopback_host(host), "{host}");
        }
    }
}
