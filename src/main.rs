use std::process::ExitCode;

use lightsoft_pubsub::AppState;
use tokio::net::TcpListener;

const LISTEN_ADDRESS: &str = "0.0.0.0:8080";
const API_KEY_ENV_VAR: &str = "PUBSUB_API_KEY";

#[tokio::main]
async fn main() -> ExitCode {
    let Some(api_key) = read_api_key() else {
        eprintln!("error: environment variable {API_KEY_ENV_VAR} must be set and not empty");
        return ExitCode::FAILURE;
    };
    match serve(api_key).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn read_api_key() -> Option<String> {
    std::env::var(API_KEY_ENV_VAR)
        .ok()
        .filter(|key| !key.is_empty())
}

async fn serve(api_key: String) -> std::io::Result<()> {
    let listener = TcpListener::bind(LISTEN_ADDRESS).await?;
    println!("listening on {LISTEN_ADDRESS}");
    axum::serve(listener, lightsoft_pubsub::app(AppState::new(api_key))).await
}
