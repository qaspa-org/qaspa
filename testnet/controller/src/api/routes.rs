use axum::Router;
use axum::extract::{DefaultBodyLimit, Request};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use std::path::PathBuf;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;

/// Maximum request body size (1 MB) - prevents OOM from large payloads
const MAX_REQUEST_SIZE: usize = 1024 * 1024;

use super::AppState;
use super::handlers::{cluster, dag, metrics_history, miners, nodes, txgen};
use super::ws;

/// Create the main API router
pub fn create_router(state: AppState, static_dir: PathBuf) -> Router {
    let allow_mutations = state.config.allow_mutations;
    let cors = cors_layer(&state.config.cors_allowed_origins);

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
        .route("/metrics/history/miners/{id}", get(metrics_history::get_miner_history));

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
        .layer(middleware::from_fn(move |req: Request, next: Next| watch_only_guard(allow_mutations, req, next)));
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
        let router = Router::new()
            .route("/x", get(|| async { "read" }).post(|| async { "write" }).delete(|| async { "gone" }))
            .layer(middleware::from_fn(move |req: Request, next: Next| watch_only_guard(allow_mutations, req, next)));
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
}
