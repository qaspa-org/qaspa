//! Claim HTTP handlers
//!
//! Axum handlers for claim-related endpoints.

use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use tracing::{debug, info, warn};
use validator::Validate;

use crate::api::AppState;
use crate::features::claim::application::services::ClaimRequest as ServiceRequest;
use crate::shared::domain::value_objects::WalletAddress;
use crate::shared::infrastructure::http::{ApiError, ApiResponse, ClientIp};

use super::dto::{ClaimHistoryItem, ClaimRequest, ClaimResponseDto};

fn network_address_prefix(network: &str) -> Option<&'static str> {
    match network {
        "mainnet" => Some("kaspa:"),
        "testnet" | "testnet-10" | "testnet-11" => Some("kaspatest:"),
        "devnet" => Some("kaspadev:"),
        "simnet" => Some("kaspasim:"),
        _ => None,
    }
}

/// POST /api/v1/{network}/claim
///
/// Request funds from the faucet for a specific network.
pub async fn claim_funds(
    Path(network): Path<String>,
    State(state): State<Arc<AppState>>,
    ClientIp(ip): ClientIp,
    Json(request): Json<ClaimRequest>,
) -> Result<Json<ApiResponse<ClaimResponseDto>>, (StatusCode, Json<ApiError>)> {
    // 1. Validate request
    if let Err(errors) = request.validate() {
        return Err(ApiError::bad_request(format!("Validation error: {}", errors)));
    }

    // 2. Validate address prefix matches network
    let expected_prefix = network_address_prefix(&network)
        .ok_or_else(|| ApiError::not_found(format!("Unknown network: {}", network)))?;

    if !request.address.starts_with(expected_prefix) {
        return Err(ApiError::bad_request(format!(
            "Address must start with '{}' for network '{}'",
            expected_prefix, network
        )));
    }

    debug!(
        "Claim request: network={}, address={}, ip={}",
        network, request.address, ip
    );

    // 3. Validate wallet address
    let wallet_address = WalletAddress::new(&request.address).map_err(|e| {
        ApiError::bad_request(format!("Invalid address: {}", e))
    })?;

    // 4. Get payout amount from config (using default for now)
    let payout_amount = state.get_payout_amount(&network);

    // 5. Build service request
    let service_request = ServiceRequest {
        address: wallet_address,
        network: network.clone(),
        captcha_token: request.captcha_token,
        ip_address: ip,
        payout_amount,
        idempotency_key: request.idempotency_key,
    };

    // 6. Execute claim
    match state.claim_service.process_claim(service_request).await {
        Ok(result) => {
            info!("Claim successful: {}", result.claim_id.to_string());
            Ok(ApiResponse::ok(ClaimResponseDto::from_service(result)))
        }
        Err(e) => {
            let error_msg = e.to_string();
            warn!("Claim failed: {}", error_msg);

            if error_msg.contains("Rate limit") {
                Err(ApiError::rate_limited())
            } else if error_msg.contains("CAPTCHA") || error_msg.contains("captcha") {
                Err(ApiError::invalid_captcha())
            } else if error_msg.contains("Insufficient") {
                Err(ApiError::insufficient_funds())
            } else {
                // Don't expose internal error details to clients
                // Log the full error for debugging but return generic message
                Err(ApiError::bad_request("Claim processing failed. Please try again.".to_string()))
            }
        }
    }
}

/// GET /api/v1/{network}/claim/{address}/history
///
/// Get claim history for an address.
///
/// # Rate Limiting
///
/// This endpoint is rate-limited to prevent enumeration attacks.
/// Limit: 30 requests per minute per IP.
pub async fn get_claim_history(
    Path((network, address)): Path<(String, String)>,
    State(state): State<Arc<AppState>>,
    ClientIp(ip): ClientIp,
) -> Result<Json<ApiResponse<Vec<ClaimHistoryItem>>>, (StatusCode, Json<ApiError>)> {
    if network_address_prefix(&network).is_none() {
        return Err(ApiError::not_found("Unknown network"));
    }

    debug!("History request: network={}, address={}, ip={}", network, address, ip);

    // Rate limit check for history endpoint (prevent enumeration attacks)
    if let Ok(check) = state.rate_limiter.check_ip(ip, &network).await {
        if !check.allowed {
            warn!("History rate limit exceeded for IP: {}", ip);
            return Err(ApiError::rate_limited());
        }
    }

    // Validate address
    let wallet_address = WalletAddress::new(&address).map_err(|e| {
        ApiError::bad_request(format!("Invalid address: {}", e))
    })?;

    // Get history from service
    match state.claim_service.get_claim_history(&wallet_address, 20).await {
        Ok(claims) => {
            let items: Vec<ClaimHistoryItem> = claims
                .into_iter()
                .map(|claim| {
                    // Use integer math to avoid f64 precision loss for large amounts
                    let sompi = claim.amount().as_sompi();
                    let whole = sompi / 100_000_000;
                    let frac = sompi % 100_000_000;
                    let amount_formatted = format!("{}.{:08} KAS", whole, frac);

                    ClaimHistoryItem {
                        claim_id: claim.id().to_string(),
                        transaction_id: claim.transaction_id().map(|id| id.to_string()),
                        amount: claim.amount().as_sompi(),
                        amount_formatted,
                        status: format!("{:?}", claim.status()).to_lowercase(),
                        created_at: claim.created_at().to_rfc3339(),
                    }
                })
                .collect();

            Ok(ApiResponse::ok(items))
        }
        Err(e) => {
            warn!("History fetch failed: {}", e);
            Err(ApiError::internal_error())
        }
    }
}
