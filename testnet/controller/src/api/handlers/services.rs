use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use std::time::Duration;

use crate::api::AppState;

/// Largest `/ready` body passed through.
const MAX_READY_BODY: usize = 256 * 1024;

/// GET /api/v1/services/ready
/// The Services API's `GET /ready` (SERVICES_READY_URL), fetched by the controller so the admin page reads it from its
/// own origin. 200 and 503 (`not_ready`, same JSON shape) pass through unchanged; anything else is a 502 with
/// `{"error": ...}`. Read-only: one GET to a fixed, operator-configured URL.
pub async fn get_ready(State(state): State<AppState>) -> Response {
    match fetch(&state.config.services_ready_url).await {
        Ok((status, body)) => (status, [(header::CONTENT_TYPE, "application/json")], body).into_response(),
        Err(error) => {
            let body = serde_json::json!({ "error": format!("{}: {}", state.config.services_ready_url, error) });
            (StatusCode::BAD_GATEWAY, axum::Json(body)).into_response()
        }
    }
}

async fn fetch(url: &str) -> Result<(StatusCode, Vec<u8>), String> {
    let client = reqwest::Client::builder().timeout(Duration::from_secs(5)).build().map_err(|e| e.to_string())?;
    let response = client.get(url).send().await.map_err(|e| e.to_string())?;
    let status = response.status().as_u16();
    if status != 200 && status != 503 {
        return Err(format!("HTTP {status}"));
    }
    let body = response.bytes().await.map_err(|e| e.to_string())?;
    if body.len() > MAX_READY_BODY || serde_json::from_slice::<serde_json::Value>(&body).is_err() {
        return Err("not a JSON /ready answer".to_string());
    }
    Ok((StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_GATEWAY), body.to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::Router;
    use axum::routing::get;

    async fn serve(router: Router) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn passes_ready_and_not_ready_through_and_rejects_the_rest() {
        let base = serve(
            Router::new()
                .route("/ready", get(|| async { r#"{"status":"ready"}"# }))
                .route("/not_ready", get(|| async { (StatusCode::SERVICE_UNAVAILABLE, r#"{"status":"not_ready"}"#) }))
                .route("/html", get(|| async { "<html>" }))
                .route("/missing", get(|| async { StatusCode::NOT_FOUND })),
        )
        .await;
        assert_eq!(fetch(&format!("{base}/ready")).await.unwrap(), (StatusCode::OK, br#"{"status":"ready"}"#.to_vec()));
        assert_eq!(fetch(&format!("{base}/not_ready")).await.unwrap().0, StatusCode::SERVICE_UNAVAILABLE);
        assert!(fetch(&format!("{base}/html")).await.is_err());
        assert_eq!(fetch(&format!("{base}/missing")).await.unwrap_err(), "HTTP 404");
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert!(fetch(&format!("http://{closed}/ready")).await.is_err());
    }
}
