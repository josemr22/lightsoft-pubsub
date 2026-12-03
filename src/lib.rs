//! Self-hosted WebSocket pub/sub server.

pub mod client_token;
pub mod hub_registry;
mod publish;
mod state;

use axum::{
    Router,
    routing::{get, post},
};

pub use state::AppState;

/// Builds the HTTP router with every route the server exposes.
pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/api/hubs/{hub}/publish", post(publish::publish))
        .with_state(state)
}

async fn health() -> &'static str {
    "ok"
}
