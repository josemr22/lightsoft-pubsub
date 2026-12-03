use std::{
    net::SocketAddr,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header::AUTHORIZATION},
};
use futures_util::{SinkExt, StreamExt};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use lightsoft_pubsub::{AppState, hub_registry::HubMessage};
use serde_json::{Value, json};
use tokio::{net::TcpStream, time::timeout};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Error as WebSocketError, Message},
};
use tower::ServiceExt;

const API_KEY: &str = "test-key";
const TOKEN_SECRET: &[u8] = b"test-secret-with-at-least-32-bytes!";
const HUB: &str = "orders";
const OTHER_HUB: &str = "invoices";
const ONE_HOUR_SECONDS: u64 = 3600;
const SHORT_HEARTBEAT: Duration = Duration::from_millis(50);
const LONG_HEARTBEAT: Duration = Duration::from_secs(3600);
const WAIT_LIMIT: Duration = Duration::from_secs(5);
const POLL_PAUSE: Duration = Duration::from_millis(10);
const PINGS_TO_SURVIVE: usize = 5;
/// Enough rounds that a random choice between pong and tick would lose at least once.
const STALLS_TO_SURVIVE: usize = 20;
const MAX_INCOMING_BYTES: usize = 1024;
const TRY_AGAIN_LATER_CODE: u16 = 1013;
const MESSAGES_BEYOND_CHANNEL_CAPACITY: usize = 200;

type Client = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct TestServer {
    address: SocketAddr,
    app: Router,
    state: AppState,
}

async fn start_server(heartbeat_interval: Duration) -> TestServer {
    let state = AppState::new(API_KEY, TOKEN_SECRET).with_heartbeat_interval(heartbeat_interval);
    let app = lightsoft_pubsub::app(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(axum::serve(listener, app.clone()).into_future());
    TestServer {
        address,
        app,
        state,
    }
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn token_for(hub: &str) -> String {
    let claims = json!({"hub": hub, "exp": now_seconds() + ONE_HOUR_SECONDS});
    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(TOKEN_SECRET).unwrap(),
    )
    .unwrap()
}

impl TestServer {
    fn url(&self, hub: &str, token: Option<&str>) -> String {
        let query = token.map(|t| format!("?token={t}")).unwrap_or_default();
        format!("ws://{}/ws/{hub}{query}", self.address)
    }

    async fn connect(&self, hub: &str) -> Client {
        let url = self.url(hub, Some(&token_for(hub)));
        connect_async(url).await.unwrap().0
    }

    async fn rejection_status(&self, hub: &str, token: Option<&str>) -> StatusCode {
        match connect_async(self.url(hub, token)).await {
            Err(WebSocketError::Http(response)) => response.status(),
            Err(other) => panic!("expected an HTTP rejection, got {other}"),
            Ok(_) => panic!("connection was unexpectedly accepted"),
        }
    }

    async fn publish_event(&self, hub: &str, event: &str) {
        let body = json!({"event": event, "data": {"id": 1}}).to_string();
        let request = Request::post(format!("/api/hubs/{hub}/publish"))
            .header("content-type", "application/json")
            .header(AUTHORIZATION, format!("Bearer {API_KEY}"))
            .body(Body::from(body))
            .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::ACCEPTED);
    }

    async fn wait_until_nobody_listens(&self, hub: &str) {
        let deadline = Instant::now() + WAIT_LIMIT;
        while self
            .state
            .registry()
            .publish(hub, HubMessage::from("probe"))
            > 0
        {
            assert!(Instant::now() < deadline, "subscriber was never released");
            tokio::time::sleep(POLL_PAUSE).await;
        }
    }
}

async fn next_message(client: &mut Client) -> Message {
    timeout(WAIT_LIMIT, client.next())
        .await
        .expect("timed out waiting for a frame")
        .expect("stream ended")
        .expect("websocket error")
}

async fn next_event(client: &mut Client) -> Value {
    match next_message(client).await {
        Message::Text(text) => serde_json::from_str(text.as_str()).unwrap(),
        other => panic!("expected a text frame, got {other:?}"),
    }
}

#[tokio::test]
async fn connected_client_receives_event_published_through_http() {
    let server = start_server(LONG_HEARTBEAT).await;
    let mut client = server.connect(HUB).await;

    server.publish_event(HUB, "order.created").await;

    let expected = json!({"event": "order.created", "data": {"id": 1}});
    assert_eq!(next_event(&mut client).await, expected);
}

#[tokio::test]
async fn every_client_of_a_hub_receives_the_event() {
    let server = start_server(LONG_HEARTBEAT).await;
    let mut first = server.connect(HUB).await;
    let mut second = server.connect(HUB).await;

    server.publish_event(HUB, "order.created").await;

    let first_event = next_event(&mut first).await;
    let second_event = next_event(&mut second).await;
    assert_eq!(first_event, second_event);
}

#[tokio::test]
async fn client_of_another_hub_does_not_receive_the_event() {
    let server = start_server(LONG_HEARTBEAT).await;
    let mut other_hub_client = server.connect(OTHER_HUB).await;

    server.publish_event(HUB, "order.created").await;
    server.publish_event(OTHER_HUB, "invoice.created").await;

    let first_event = next_event(&mut other_hub_client).await;
    assert_eq!(first_event["event"], "invoice.created");
}

#[tokio::test]
async fn missing_token_is_unauthorized() {
    let server = start_server(LONG_HEARTBEAT).await;

    let status = server.rejection_status(HUB, None).await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn invalid_token_is_unauthorized() {
    let server = start_server(LONG_HEARTBEAT).await;

    let status = server.rejection_status(HUB, Some("not-a-jwt")).await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn token_for_another_hub_is_unauthorized() {
    let server = start_server(LONG_HEARTBEAT).await;

    let status = server
        .rejection_status(HUB, Some(&token_for(OTHER_HUB)))
        .await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn invalid_hub_name_is_a_bad_request() {
    let server = start_server(LONG_HEARTBEAT).await;
    let hub = "bad.hub";

    let status = server.rejection_status(hub, Some(&token_for(hub))).await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn server_pings_connected_clients() {
    let server = start_server(SHORT_HEARTBEAT).await;
    let mut client = server.connect(HUB).await;

    let message = next_message(&mut client).await;

    assert!(matches!(message, Message::Ping(_)), "got {message:?}");
}

#[tokio::test]
async fn client_that_answers_pings_stays_connected() {
    let server = start_server(SHORT_HEARTBEAT).await;
    let mut client = server.connect(HUB).await;

    for _ in 0..PINGS_TO_SURVIVE {
        assert!(matches!(next_message(&mut client).await, Message::Ping(_)));
    }

    let delivered = server.state.registry().publish(HUB, HubMessage::from("{}"));
    assert_eq!(delivered, 1);
}

#[tokio::test]
async fn client_that_never_answers_is_disconnected() {
    let server = start_server(SHORT_HEARTBEAT).await;
    // Held but never polled: tungstenite only replies to pings while reading.
    let _silent_client = server.connect(HUB).await;

    server.wait_until_nobody_listens(HUB).await;
}

#[tokio::test]
async fn lagging_client_is_closed_with_try_again_later() {
    let server = start_server(LONG_HEARTBEAT).await;
    let mut client = server.connect(HUB).await;
    for _ in 0..MESSAGES_BEYOND_CHANNEL_CAPACITY {
        server.state.registry().publish(HUB, HubMessage::from("{}"));
    }

    let message = next_message(&mut client).await;

    let Message::Close(Some(frame)) = message else {
        panic!("expected a close frame with a code, got {message:?}");
    };
    assert_eq!(u16::from(frame.code), TRY_AGAIN_LATER_CODE);
}

#[tokio::test]
async fn disconnected_client_stops_receiving_events() {
    let server = start_server(LONG_HEARTBEAT).await;
    let mut client = server.connect(HUB).await;
    client.close(None).await.unwrap();
    drop(client);

    server.wait_until_nobody_listens(HUB).await;
}

#[tokio::test]
async fn pong_that_arrives_together_with_the_heartbeat_keeps_the_client_connected() {
    let server = start_server(SHORT_HEARTBEAT).await;
    let mut client = server.connect(HUB).await;

    for _ in 0..STALLS_TO_SURVIVE {
        let message = next_message(&mut client).await;
        assert!(matches!(message, Message::Ping(_)), "got {message:?}");
        client.flush().await.unwrap();
        // Blocking the only runtime thread makes the pong and the next tick
        // ready at the same time when the session resumes.
        std::thread::sleep(SHORT_HEARTBEAT * 2);
    }
}

#[tokio::test]
async fn client_close_completes_the_closing_handshake() {
    let server = start_server(LONG_HEARTBEAT).await;
    let mut client = server.connect(HUB).await;

    client.close(None).await.unwrap();

    let reply = next_message(&mut client).await;
    assert!(matches!(reply, Message::Close(_)), "got {reply:?}");
}

#[tokio::test]
async fn oversized_incoming_message_ends_the_session() {
    let server = start_server(LONG_HEARTBEAT).await;
    let mut client = server.connect(HUB).await;
    let oversized = "x".repeat(MAX_INCOMING_BYTES + 1);

    client.send(Message::text(oversized)).await.unwrap();

    server.wait_until_nobody_listens(HUB).await;
}

#[tokio::test]
async fn incoming_message_at_the_size_limit_keeps_the_session_open() {
    let server = start_server(LONG_HEARTBEAT).await;
    let mut client = server.connect(HUB).await;
    let largest_allowed = "x".repeat(MAX_INCOMING_BYTES);

    client.send(Message::text(largest_allowed)).await.unwrap();
    client
        .send(Message::Ping(Default::default()))
        .await
        .unwrap();

    // The pong proves the server processed the message before it.
    let reply = next_message(&mut client).await;
    assert!(matches!(reply, Message::Pong(_)), "got {reply:?}");
}
