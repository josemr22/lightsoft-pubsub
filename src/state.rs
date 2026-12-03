//! Shared application state handed to every request handler.

use std::sync::Arc;

use crate::hub_registry::HubRegistry;

/// State shared by all routes; cheap to clone.
#[derive(Clone)]
pub struct AppState {
    registry: Arc<HubRegistry>,
    publisher_api_key: Arc<str>,
}

impl AppState {
    /// Creates state with an empty hub registry and the key backends must present to publish.
    pub fn new(publisher_api_key: impl Into<Arc<str>>) -> Self {
        Self {
            registry: Arc::new(HubRegistry::new()),
            publisher_api_key: publisher_api_key.into(),
        }
    }

    pub fn registry(&self) -> &Arc<HubRegistry> {
        &self.registry
    }

    pub(crate) fn publisher_api_key(&self) -> &str {
        &self.publisher_api_key
    }
}
