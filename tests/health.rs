use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use lightsoft_pubsub::AppState;
use tower::ServiceExt;

const TOKEN_SECRET: &[u8] = b"test-secret-with-at-least-32-bytes!";

#[tokio::test]
async fn health_returns_ok() {
    let app = lightsoft_pubsub::app(AppState::new("test-key", TOKEN_SECRET));

    let response = app
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}
