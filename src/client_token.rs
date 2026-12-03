//! Validation of the JWTs browsers present when opening a WebSocket.

use std::fmt;

use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode};
use serde::Deserialize;

const EXPIRATION_CLAIM: &str = "exp";
const EMPTY_SECRET_MESSAGE: &str = "client token secret must not be empty";

/// Why a client token was rejected.
#[derive(Debug, PartialEq, Eq)]
pub enum ClientTokenError {
    /// Bad signature, malformed, expired, wrong algorithm or missing claims.
    Invalid,
    /// The token is authentic but was issued for a different hub.
    HubMismatch,
}

impl fmt::Display for ClientTokenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid => formatter.write_str("invalid client token"),
            Self::HubMismatch => formatter.write_str("client token issued for another hub"),
        }
    }
}

impl std::error::Error for ClientTokenError {}

#[derive(Deserialize)]
struct Claims {
    hub: String,
}

/// Verifies HS256 client tokens signed with the secret shared with the publisher backend.
pub struct ClientTokenValidator {
    decoding_key: DecodingKey,
    validation: Validation,
}

impl ClientTokenValidator {
    /// Creates a validator that accepts only HS256 tokens carrying `hub` and `exp`.
    ///
    /// # Panics
    ///
    /// Panics if `secret` is empty; callers must reject that at configuration time.
    pub fn new(secret: &[u8]) -> Self {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.set_required_spec_claims(&[EXPIRATION_CLAIM]);
        Self {
            decoding_key: DecodingKey::from_secret(secret).expect(EMPTY_SECRET_MESSAGE),
            validation,
        }
    }

    /// Accepts the token only if it is authentic, unexpired and issued for `hub`.
    pub fn validate(&self, token: &str, hub: &str) -> Result<(), ClientTokenError> {
        let data = decode::<Claims>(token, &self.decoding_key, &self.validation)
            .map_err(|_| ClientTokenError::Invalid)?;
        if data.claims.hub != hub {
            return Err(ClientTokenError::HubMismatch);
        }
        Ok(())
    }
}
