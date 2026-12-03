use std::process::ExitCode;

use lightsoft_pubsub::AppState;
use tokio::net::TcpListener;

const LISTEN_ADDRESS: &str = "0.0.0.0:8080";
const API_KEY_ENV_VAR: &str = "PUBSUB_API_KEY";
const JWT_SECRET_ENV_VAR: &str = "PUBSUB_JWT_SECRET";
/// HS256 secrets shorter than the 256-bit hash output weaken the signature.
const MINIMUM_JWT_SECRET_BYTES: usize = 32;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), String> {
    let state = state_from_environment()?;
    serve(state).await.map_err(|error| error.to_string())
}

fn state_from_environment() -> Result<AppState, String> {
    let api_key = read_required_env(API_KEY_ENV_VAR)?;
    let jwt_secret = read_jwt_secret()?;
    Ok(AppState::new(api_key, jwt_secret.as_bytes()))
}

fn read_jwt_secret() -> Result<String, String> {
    let secret = read_required_env(JWT_SECRET_ENV_VAR)?;
    if secret.len() < MINIMUM_JWT_SECRET_BYTES {
        return Err(format!(
            "environment variable {JWT_SECRET_ENV_VAR} must be at least {MINIMUM_JWT_SECRET_BYTES} bytes long"
        ));
    }
    Ok(secret)
}

fn read_required_env(name: &str) -> Result<String, String> {
    std::env::var(name)
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("environment variable {name} must be set and not empty"))
}

async fn serve(state: AppState) -> std::io::Result<()> {
    let listener = TcpListener::bind(LISTEN_ADDRESS).await?;
    println!("listening on {LISTEN_ADDRESS}");
    axum::serve(listener, lightsoft_pubsub::app(state)).await
}
