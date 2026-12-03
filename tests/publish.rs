use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header::AUTHORIZATION},
    response::Response,
};
use http_body_util::BodyExt;
use lightsoft_pubsub::AppState;
use serde_json::{Value, json};
use tower::ServiceExt;

const API_KEY: &str = "test-key";
const TOKEN_SECRET: &[u8] = b"test-secret-with-at-least-32-bytes!";
const HUB: &str = "orders";

fn app_with_state() -> (Router, AppState) {
    let state = AppState::new(API_KEY, TOKEN_SECRET);
    (lightsoft_pubsub::app(state.clone()), state)
}

fn order_created_body() -> String {
    json!({"event": "order.created", "data": {"id": 1}}).to_string()
}

fn publish_request(hub: &str, authorization: Option<&str>) -> Request<Body> {
    let mut builder = Request::post(format!("/api/hubs/{hub}/publish"))
        .header("content-type", "application/json");
    if let Some(value) = authorization {
        builder = builder.header(AUTHORIZATION, value);
    }
    builder.body(Body::from(order_created_body())).unwrap()
}

fn bearer(key: &str) -> String {
    format!("Bearer {key}")
}

async fn response_json(response: Response) -> Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn valid_publish_is_accepted_and_reports_one_delivery() {
    let (app, state) = app_with_state();
    let _subscriber = state.registry().subscribe(HUB);

    let response = app
        .oneshot(publish_request(HUB, Some(&bearer(API_KEY))))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::ACCEPTED);
    assert_eq!(response_json(response).await, json!({"delivered": 1}));
}

#[tokio::test]
async fn subscriber_receives_event_and_data_envelope() {
    let (app, state) = app_with_state();
    let mut subscriber = state.registry().subscribe(HUB);

    app.oneshot(publish_request(HUB, Some(&bearer(API_KEY))))
        .await
        .unwrap();

    let message = subscriber.recv().await.unwrap();
    let received: Value = serde_json::from_str(&message).unwrap();
    assert_eq!(
        received,
        json!({"event": "order.created", "data": {"id": 1}})
    );
}

#[tokio::test]
async fn missing_authorization_is_unauthorized() {
    let (app, _state) = app_with_state();

    let response = app.oneshot(publish_request(HUB, None)).await.unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn wrong_key_is_unauthorized() {
    let (app, _state) = app_with_state();

    let response = app
        .oneshot(publish_request(HUB, Some(&bearer("wrong-key"))))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn non_bearer_scheme_is_unauthorized() {
    let (app, _state) = app_with_state();

    let response = app
        .oneshot(publish_request(HUB, Some(&format!("Basic {API_KEY}"))))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn invalid_hub_name_is_bad_request() {
    let (app, _state) = app_with_state();

    let response = app
        .oneshot(publish_request("bad.hub", Some(&bearer(API_KEY))))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn publish_without_subscribers_delivers_to_nobody() {
    let (app, _state) = app_with_state();

    let response = app
        .oneshot(publish_request(HUB, Some(&bearer(API_KEY))))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::ACCEPTED);
    assert_eq!(response_json(response).await, json!({"delivered": 0}));
}
