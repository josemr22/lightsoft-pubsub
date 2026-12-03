//! Self-hosted WebSocket pub/sub server.

pub mod hub_registry;

use axum::{Router, routing::get};

/// Builds the HTTP router with every route the server exposes.
pub fn app() -> Router {
    Router::new().route("/health", get(health))
}

async fn health() -> &'static str {
    "ok"
}
