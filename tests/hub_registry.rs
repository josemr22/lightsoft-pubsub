use std::sync::Arc;

use lightsoft_pubsub::hub_registry::HubRegistry;

fn message(text: &str) -> Arc<str> {
    Arc::from(text)
}

#[tokio::test]
async fn subscriber_receives_published_message() {
    let registry = HubRegistry::new();
    let mut subscriber = registry.subscribe("orders");

    registry.publish("orders", message("created"));

    assert_eq!(&*subscriber.recv().await.unwrap(), "created");
}

#[tokio::test]
async fn every_subscriber_of_a_hub_receives_the_message() {
    let registry = HubRegistry::new();
    let mut first = registry.subscribe("orders");
    let mut second = registry.subscribe("orders");

    registry.publish("orders", message("created"));

    assert_eq!(&*first.recv().await.unwrap(), "created");
    assert_eq!(&*second.recv().await.unwrap(), "created");
}

#[tokio::test]
async fn subscribers_of_other_hubs_do_not_receive_the_message() {
    let registry = HubRegistry::new();
    let mut other_hub = registry.subscribe("invoices");

    registry.publish("orders", message("created"));

    assert!(other_hub.try_recv().is_err());
}

#[test]
fn publish_returns_the_number_of_subscribers_reached() {
    let registry = HubRegistry::new();
    let _first = registry.subscribe("orders");
    let _second = registry.subscribe("orders");

    assert_eq!(registry.publish("orders", message("created")), 2);
}

#[test]
fn publish_to_a_hub_without_subscribers_reaches_nobody() {
    let registry = HubRegistry::new();

    assert_eq!(registry.publish("orders", message("created")), 0);
}

#[test]
fn hub_is_removed_once_its_last_subscriber_is_gone() {
    let registry = HubRegistry::new();
    drop(registry.subscribe("orders"));

    registry.publish("orders", message("created"));

    assert_eq!(registry.hub_count(), 0);
}
