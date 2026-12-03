use std::collections::HashMap;

use lightsoft_pubsub::config::{Config, ConfigError};

const VALID_KEY: &str = "publisher-key";
const VALID_SECRET: &str = "secret-with-at-least-32-bytes-ok!";

fn lookup_from<'a>(variables: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    let variables: HashMap<&str, &str> = variables.iter().copied().collect();
    move |name| variables.get(name).map(|value| value.to_string())
}

#[test]
fn listen_address_defaults_to_all_interfaces_on_8080() {
    let lookup = lookup_from(&[
        ("PUBSUB_API_KEY", VALID_KEY),
        ("PUBSUB_JWT_SECRET", VALID_SECRET),
    ]);

    let config = Config::from_lookup(lookup).unwrap();

    assert_eq!(config.listen_address, "0.0.0.0:8080".parse().unwrap());
}

#[test]
fn listen_address_can_be_customized() {
    let lookup = lookup_from(&[
        ("PUBSUB_API_KEY", VALID_KEY),
        ("PUBSUB_JWT_SECRET", VALID_SECRET),
        ("PUBSUB_LISTEN_ADDRESS", "127.0.0.1:9000"),
    ]);

    let config = Config::from_lookup(lookup).unwrap();

    assert_eq!(config.listen_address, "127.0.0.1:9000".parse().unwrap());
}

#[test]
fn invalid_listen_address_is_rejected() {
    let lookup = lookup_from(&[
        ("PUBSUB_API_KEY", VALID_KEY),
        ("PUBSUB_JWT_SECRET", VALID_SECRET),
        ("PUBSUB_LISTEN_ADDRESS", "not-an-address"),
    ]);

    let error = Config::from_lookup(lookup).unwrap_err();

    assert!(matches!(error, ConfigError::InvalidListenAddress));
    assert!(error.to_string().contains("PUBSUB_LISTEN_ADDRESS"));
}

#[test]
fn missing_api_key_is_rejected() {
    let lookup = lookup_from(&[("PUBSUB_JWT_SECRET", VALID_SECRET)]);

    let error = Config::from_lookup(lookup).unwrap_err();

    assert!(matches!(error, ConfigError::MissingApiKey));
    assert!(error.to_string().contains("PUBSUB_API_KEY"));
}

#[test]
fn empty_api_key_is_rejected() {
    let lookup = lookup_from(&[("PUBSUB_API_KEY", ""), ("PUBSUB_JWT_SECRET", VALID_SECRET)]);

    let error = Config::from_lookup(lookup).unwrap_err();

    assert!(matches!(error, ConfigError::MissingApiKey));
}

#[test]
fn missing_jwt_secret_is_rejected() {
    let lookup = lookup_from(&[("PUBSUB_API_KEY", VALID_KEY)]);

    let error = Config::from_lookup(lookup).unwrap_err();

    assert!(matches!(error, ConfigError::MissingJwtSecret));
    assert!(error.to_string().contains("PUBSUB_JWT_SECRET"));
}

#[test]
fn short_jwt_secret_is_rejected_without_echoing_it() {
    const SHORT_SECRET: &str = "too-short-secret";
    let lookup = lookup_from(&[
        ("PUBSUB_API_KEY", VALID_KEY),
        ("PUBSUB_JWT_SECRET", SHORT_SECRET),
    ]);

    let error = Config::from_lookup(lookup).unwrap_err();

    assert!(matches!(error, ConfigError::JwtSecretTooShort));
    assert!(!error.to_string().contains(SHORT_SECRET));
}
