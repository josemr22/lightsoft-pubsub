//! `POST /api/hubs/{hub}/publish`: lets the backend broadcast an event to a hub.

use std::sync::Arc;

use axum::{
    Json,
    extract::{FromRequestParts, Path, State},
    http::{HeaderMap, StatusCode, header::AUTHORIZATION, request::Parts},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use subtle::ConstantTimeEq;

use crate::{AppState, hub_registry::HubMessage};

const BEARER_PREFIX: &str = "Bearer ";
const MAX_HUB_NAME_LENGTH: usize = 64;

#[derive(Deserialize)]
pub struct PublishRequest {
    event: String,
    #[serde(default)]
    data: Value,
}

#[derive(Serialize)]
pub struct PublishResponse {
    delivered: usize,
}

/// Proof that the request carried the configured publisher API key.
pub struct AuthorizedPublisher;

impl FromRequestParts<AppState> for AuthorizedPublisher {
    type Rejection = StatusCode;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let presented_key = bearer_token(&parts.headers).ok_or(StatusCode::UNAUTHORIZED)?;
        if keys_match(presented_key, state.publisher_api_key()) {
            Ok(Self)
        } else {
            Err(StatusCode::UNAUTHORIZED)
        }
    }
}

pub async fn publish(
    _publisher: AuthorizedPublisher,
    State(state): State<AppState>,
    Path(hub): Path<String>,
    Json(request): Json<PublishRequest>,
) -> Result<(StatusCode, Json<PublishResponse>), StatusCode> {
    if !is_valid_hub_name(&hub) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let message = serialize_message(&request).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let delivered = state.registry().publish(&hub, message);
    Ok((StatusCode::ACCEPTED, Json(PublishResponse { delivered })))
}

fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix(BEARER_PREFIX)
}

/// Constant-time comparison so response timing does not leak the key.
fn keys_match(presented: &str, expected: &str) -> bool {
    presented.as_bytes().ct_eq(expected.as_bytes()).into()
}

fn is_valid_hub_name(hub: &str) -> bool {
    let length_is_valid = (1..=MAX_HUB_NAME_LENGTH).contains(&hub.len());
    length_is_valid
        && hub
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn serialize_message(request: &PublishRequest) -> serde_json::Result<HubMessage> {
    let envelope = serde_json::json!({ "event": request.event, "data": request.data });
    serde_json::to_string(&envelope).map(Arc::from)
}
