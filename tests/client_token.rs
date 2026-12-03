use std::time::{SystemTime, UNIX_EPOCH};

use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use lightsoft_pubsub::client_token::{ClientTokenError, ClientTokenValidator};
use serde_json::{Value, json};

const SECRET: &[u8] = b"test-secret-with-at-least-32-bytes!";
const OTHER_SECRET: &[u8] = b"another-secret-with-32-bytes-long!!";
const HUB: &str = "orders";
const ONE_HOUR_SECONDS: u64 = 3600;
const WELL_BEYOND_LEEWAY_SECONDS: u64 = 3600;

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn sign(claims: &Value, algorithm: Algorithm, secret: &[u8]) -> String {
    encode(
        &Header::new(algorithm),
        claims,
        &EncodingKey::from_secret(secret).unwrap(),
    )
    .unwrap()
}

fn token_for(hub: &str, expires_at: u64) -> String {
    sign(
        &json!({"hub": hub, "exp": expires_at}),
        Algorithm::HS256,
        SECRET,
    )
}

fn validator() -> ClientTokenValidator {
    ClientTokenValidator::new(SECRET)
}

#[test]
fn valid_token_for_same_hub_is_accepted() {
    let token = token_for(HUB, now_seconds() + ONE_HOUR_SECONDS);

    assert_eq!(validator().validate(&token, HUB), Ok(()));
}

#[test]
fn token_for_another_hub_is_a_hub_mismatch() {
    let token = token_for("invoices", now_seconds() + ONE_HOUR_SECONDS);

    assert_eq!(
        validator().validate(&token, HUB),
        Err(ClientTokenError::HubMismatch)
    );
}

#[test]
fn expired_token_is_invalid() {
    let token = token_for(HUB, now_seconds() - WELL_BEYOND_LEEWAY_SECONDS);

    assert_eq!(
        validator().validate(&token, HUB),
        Err(ClientTokenError::Invalid)
    );
}

#[test]
fn token_signed_with_another_secret_is_invalid() {
    let claims = json!({"hub": HUB, "exp": now_seconds() + ONE_HOUR_SECONDS});
    let token = sign(&claims, Algorithm::HS256, OTHER_SECRET);

    assert_eq!(
        validator().validate(&token, HUB),
        Err(ClientTokenError::Invalid)
    );
}

#[test]
fn malformed_token_is_invalid() {
    assert_eq!(
        validator().validate("not-a-jwt", HUB),
        Err(ClientTokenError::Invalid)
    );
}

#[test]
fn token_without_expiration_is_invalid() {
    let token = sign(&json!({"hub": HUB}), Algorithm::HS256, SECRET);

    assert_eq!(
        validator().validate(&token, HUB),
        Err(ClientTokenError::Invalid)
    );
}

#[test]
fn token_signed_with_another_algorithm_is_invalid() {
    let claims = json!({"hub": HUB, "exp": now_seconds() + ONE_HOUR_SECONDS});
    let token = sign(&claims, Algorithm::HS512, SECRET);

    assert_eq!(
        validator().validate(&token, HUB),
        Err(ClientTokenError::Invalid)
    );
}
