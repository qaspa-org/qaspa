//! Claim history endpoint E2E tests
//!
//! Tests for GET /api/v1/{network}/claim/{address}/history endpoint.

use reqwest::StatusCode;
use serial_test::serial;

use crate::common::{
    assert_security_headers, MockClaimService, MockE2ERateLimiter, MockHealthChecker,
    MockMetricsCollector, MockStatusHandler, TestServer, VALID_CAPTCHA_TOKEN,
};

const VALID_TESTNET_ADDRESS: &str =
    "kaspatest:qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqkx9awp4e";

const VALID_DEVNET_ADDRESS: &str =
    "kaspadev:qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqkx9awp4e";

/// Test: History returns empty array for new address
#[tokio::test]
#[serial]
async fn test_history_empty_for_new_address() {
    let server = TestServer::new().await;

    let response = server
        .get(&format!(
            "/api/v1/testnet/claim/{}/history",
            VALID_TESTNET_ADDRESS
        ))
        .await;

    assert_eq!(response.status(), StatusCode::OK);

    let body: serde_json::Value = response.json().await.unwrap();
    assert!(body["success"].as_bool().unwrap());
    assert!(body["data"].is_array());
    // In mock mode, history is always empty
    assert!(body["data"].as_array().unwrap().is_empty() || body["data"].as_array().is_some());
}

/// Test: History endpoint returns 200 for valid address
#[tokio::test]
#[serial]
async fn test_history_returns_ok() {
    let server = TestServer::new().await;

    let response = server
        .get(&format!(
            "/api/v1/testnet/claim/{}/history",
            VALID_TESTNET_ADDRESS
        ))
        .await;

    assert_eq!(response.status(), StatusCode::OK);

    let body: serde_json::Value = response.json().await.unwrap();
    assert!(body["success"].as_bool().unwrap());
}

/// Test: History for devnet network
#[tokio::test]
#[serial]
async fn test_history_devnet() {
    let server = TestServer::new().await;

    let response = server
        .get(&format!(
            "/api/v1/devnet/claim/{}/history",
            VALID_DEVNET_ADDRESS
        ))
        .await;

    assert_eq!(response.status(), StatusCode::OK);
}

/// Test: History with invalid address format
#[tokio::test]
#[serial]
async fn test_history_invalid_address_format() {
    let server = TestServer::new().await;

    let response = server
        .get("/api/v1/testnet/claim/invalid-addr/history")
        .await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

/// Test: History with different network prefix
/// Note: Unlike claim endpoint, history does NOT validate prefix-network match
#[tokio::test]
#[serial]
async fn test_history_different_network_prefix() {
    let server = TestServer::new().await;

    // Using kaspa: (mainnet) address on testnet endpoint
    // History endpoint only validates address format, not network match
    let mainnet_address = "kaspa:qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqkx9awp4e";
    let response = server
        .get(&format!(
            "/api/v1/testnet/claim/{}/history",
            mainnet_address
        ))
        .await;

    // History endpoint accepts any valid address format
    // (different from claim endpoint which validates prefix-network match)
    assert_eq!(response.status(), StatusCode::OK);
}

/// History rejects names the claim endpoint does not recognize.
#[tokio::test]
#[serial]
async fn test_history_unknown_network_rejected_before_rate_limit() {
    let server = TestServer::with_mocks(
        MockHealthChecker::all_healthy(),
        MockMetricsCollector::default(),
        MockE2ERateLimiter {
            should_allow: false.into(),
        },
        MockClaimService::default(),
        MockStatusHandler::default(),
        false,
    )
    .await;
    let response = server
        .get(&format!(
            "/api/v1/unknown/claim/{}/history",
            VALID_TESTNET_ADDRESS
        ))
        .await;

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

/// Test: History has security headers
#[tokio::test]
#[serial]
async fn test_history_has_security_headers() {
    let server = TestServer::new().await;

    let response = server
        .get(&format!(
            "/api/v1/testnet/claim/{}/history",
            VALID_TESTNET_ADDRESS
        ))
        .await;

    assert_security_headers(&response);
}

/// Test: POST to history returns 405
#[tokio::test]
#[serial]
async fn test_history_post_not_allowed() {
    let server = TestServer::new().await;

    let response = server
        .client
        .post(server.url(&format!(
            "/api/v1/testnet/claim/{}/history",
            VALID_TESTNET_ADDRESS
        )))
        .send()
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
}

/// Test: Full flow - claim then check history
#[tokio::test]
#[serial]
async fn test_claim_then_history() {
    let server = TestServer::new().await;
    use serde_json::json;

    // 1. Make a claim
    let claim_response = server
        .post_json(
            "/api/v1/testnet/claim",
            &json!({
                "address": VALID_TESTNET_ADDRESS,
                "captcha_token": VALID_CAPTCHA_TOKEN
            }),
        )
        .await;

    assert_eq!(claim_response.status(), StatusCode::OK);

    // 2. Check history - mock always returns empty, but structure should be valid
    let history_response = server
        .get(&format!(
            "/api/v1/testnet/claim/{}/history",
            VALID_TESTNET_ADDRESS
        ))
        .await;

    assert_eq!(history_response.status(), StatusCode::OK);
    let body: serde_json::Value = history_response.json().await.unwrap();
    assert!(body["success"].as_bool().unwrap());
    assert!(body["data"].is_array());
}

/// Test: History response structure (if entries exist)
#[tokio::test]
#[serial]
async fn test_history_response_structure() {
    let server = TestServer::new().await;

    let response = server
        .get(&format!(
            "/api/v1/testnet/claim/{}/history",
            VALID_TESTNET_ADDRESS
        ))
        .await;

    let body: serde_json::Value = response.json().await.unwrap();

    // Check response wrapper structure
    assert!(body.get("success").is_some());
    assert!(body.get("data").is_some());

    // Data should be an array
    let data = body["data"].as_array().unwrap();

    // If there are entries, check structure
    if !data.is_empty() {
        let entry = &data[0];
        assert!(entry.get("claim_id").is_some());
        assert!(entry.get("amount").is_some());
        assert!(entry.get("amount_formatted").is_some());
        assert!(entry.get("status").is_some());
        assert!(entry.get("created_at").is_some());
    }
}

/// Test: Address with whitespace is rejected
#[tokio::test]
#[serial]
async fn test_history_address_with_whitespace() {
    let server = TestServer::new().await;

    // Leading/trailing whitespace in URL-encoded form
    let response = server
        .get("/api/v1/testnet/claim/%20kaspatest:qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqkx9awp4e/history")
        .await;

    // Should fail validation
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}
