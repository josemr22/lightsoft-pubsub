//! Shared application state handed to every request handler.

use std::{sync::Arc, time::Duration};

use crate::client_token::ClientTokenValidator;
use crate::hub_registry::HubRegistry;

/// How often the server pings a WebSocket client to check it is still alive.
const DEFAULT_HEARTBEAT_INTERVAL: Duration = Duration::from_secs(30);

/// State shared by all routes; cheap to clone.
#[derive(Clone)]
pub struct AppState {
    registry: Arc<HubRegistry>,
    publisher_api_key: Arc<str>,
    client_tokens: Arc<ClientTokenValidator>,
    heartbeat_interval: Duration,
}

impl AppState {
    /// Creates state with an empty hub registry, the key backends must present to publish
    /// and the secret that signs browser tokens.
    pub fn new(publisher_api_key: impl Into<Arc<str>>, client_token_secret: &[u8]) -> Self {
        Self {
            registry: Arc::new(HubRegistry::new()),
            publisher_api_key: publisher_api_key.into(),
            client_tokens: Arc::new(ClientTokenValidator::new(client_token_secret)),
            heartbeat_interval: DEFAULT_HEARTBEAT_INTERVAL,
        }
    }

    /// Overrides how often WebSocket clients are pinged.
    pub fn with_heartbeat_interval(mut self, heartbeat_interval: Duration) -> Self {
        self.heartbeat_interval = heartbeat_interval;
        self
    }

    pub fn registry(&self) -> &Arc<HubRegistry> {
        &self.registry
    }

    pub fn client_tokens(&self) -> &ClientTokenValidator {
        &self.client_tokens
    }

    pub(crate) fn heartbeat_interval(&self) -> Duration {
        self.heartbeat_interval
    }

    pub(crate) fn publisher_api_key(&self) -> &str {
        &self.publisher_api_key
    }
}
