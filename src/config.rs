//! Server configuration read from environment variables.

use std::{fmt, net::SocketAddr};

const API_KEY_VARIABLE: &str = "PUBSUB_API_KEY";
const JWT_SECRET_VARIABLE: &str = "PUBSUB_JWT_SECRET";
const LISTEN_ADDRESS_VARIABLE: &str = "PUBSUB_LISTEN_ADDRESS";
const DEFAULT_LISTEN_ADDRESS: &str = "0.0.0.0:8080";
/// HS256 secrets shorter than the 256-bit hash output weaken the signature.
const MINIMUM_JWT_SECRET_BYTES: usize = 32;

/// Why the environment does not describe a runnable server.
///
/// Messages name the variable and never include its value, because values are secrets.
#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    MissingApiKey,
    MissingJwtSecret,
    JwtSecretTooShort,
    InvalidListenAddress,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingApiKey => {
                write!(
                    formatter,
                    "environment variable {API_KEY_VARIABLE} must be set and not empty"
                )
            }
            Self::MissingJwtSecret => {
                write!(
                    formatter,
                    "environment variable {JWT_SECRET_VARIABLE} must be set and not empty"
                )
            }
            Self::JwtSecretTooShort => write!(
                formatter,
                "environment variable {JWT_SECRET_VARIABLE} must be at least {MINIMUM_JWT_SECRET_BYTES} bytes long"
            ),
            Self::InvalidListenAddress => write!(
                formatter,
                "environment variable {LISTEN_ADDRESS_VARIABLE} must be a socket address such as {DEFAULT_LISTEN_ADDRESS}"
            ),
        }
    }
}

impl std::error::Error for ConfigError {}

/// Validated server settings.
pub struct Config {
    pub listen_address: SocketAddr,
    pub publisher_api_key: String,
    pub client_token_secret: String,
}

impl fmt::Debug for Config {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Config")
            .field("listen_address", &self.listen_address)
            .finish_non_exhaustive()
    }
}

impl Config {
    /// Builds the configuration from `lookup`, which maps a variable name to its value.
    ///
    /// Taking a lookup instead of reading the process environment keeps tests free of global state.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        Ok(Self {
            listen_address: read_listen_address(&lookup)?,
            publisher_api_key: read_non_empty(&lookup, API_KEY_VARIABLE)
                .ok_or(ConfigError::MissingApiKey)?,
            client_token_secret: read_jwt_secret(&lookup)?,
        })
    }
}

fn read_listen_address(
    lookup: &impl Fn(&str) -> Option<String>,
) -> Result<SocketAddr, ConfigError> {
    let raw = lookup(LISTEN_ADDRESS_VARIABLE).unwrap_or_else(|| DEFAULT_LISTEN_ADDRESS.to_owned());
    raw.parse().map_err(|_| ConfigError::InvalidListenAddress)
}

fn read_jwt_secret(lookup: &impl Fn(&str) -> Option<String>) -> Result<String, ConfigError> {
    let secret =
        read_non_empty(lookup, JWT_SECRET_VARIABLE).ok_or(ConfigError::MissingJwtSecret)?;
    if secret.len() < MINIMUM_JWT_SECRET_BYTES {
        return Err(ConfigError::JwtSecretTooShort);
    }
    Ok(secret)
}

fn read_non_empty(lookup: &impl Fn(&str) -> Option<String>, name: &str) -> Option<String> {
    lookup(name).filter(|value| !value.is_empty())
}
