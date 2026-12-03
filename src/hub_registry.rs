//! In-memory registry of hubs, each backed by a broadcast channel.

use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

use tokio::sync::broadcast::{self, Receiver, Sender};

/// Messages buffered per hub before slow subscribers start lagging.
const CHANNEL_CAPACITY: usize = 64;

/// A panic while holding the lock leaves the registry unusable; fail loudly.
const LOCK_POISONED: &str = "hub registry lock poisoned";

/// A serialized event, shared cheaply between every subscriber of a hub.
pub type HubMessage = Arc<str>;

/// Routes published messages to every subscriber of the same hub.
///
/// Hubs are created on first subscription and removed when a publish
/// finds that nobody is listening anymore.
#[derive(Default)]
pub struct HubRegistry {
    channels: RwLock<HashMap<String, Sender<HubMessage>>>,
}

impl HubRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Subscribes to a hub, creating it if it does not exist yet.
    pub fn subscribe(&self, hub: &str) -> Receiver<HubMessage> {
        let mut channels = self.channels.write().expect(LOCK_POISONED);
        channels
            .entry(hub.to_owned())
            .or_insert_with(|| broadcast::channel(CHANNEL_CAPACITY).0)
            .subscribe()
    }

    /// Sends a message to every current subscriber of a hub.
    ///
    /// Returns how many subscribers were reached.
    pub fn publish(&self, hub: &str, message: HubMessage) -> usize {
        let delivered = self.send(hub, message);
        if delivered == 0 {
            self.remove_idle_hub(hub);
        }
        delivered
    }

    /// Number of hubs currently tracked.
    pub fn hub_count(&self) -> usize {
        self.channels.read().expect(LOCK_POISONED).len()
    }

    fn send(&self, hub: &str, message: HubMessage) -> usize {
        let channels = self.channels.read().expect(LOCK_POISONED);
        channels
            .get(hub)
            .and_then(|sender| sender.send(message).ok())
            .unwrap_or(0)
    }

    fn remove_idle_hub(&self, hub: &str) {
        let mut channels = self.channels.write().expect(LOCK_POISONED);
        if channels
            .get(hub)
            .is_some_and(|sender| sender.receiver_count() == 0)
        {
            channels.remove(hub);
        }
    }
}
