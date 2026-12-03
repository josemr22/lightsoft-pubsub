use std::process::ExitCode;

use lightsoft_pubsub::{AppState, config::Config};
use tokio::net::TcpListener;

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
    let config =
        Config::from_lookup(|name| std::env::var(name).ok()).map_err(|error| error.to_string())?;
    serve(config).await.map_err(|error| error.to_string())
}

async fn serve(config: Config) -> std::io::Result<()> {
    let state = AppState::new(
        config.publisher_api_key,
        config.client_token_secret.as_bytes(),
    );
    let listener = TcpListener::bind(config.listen_address).await?;
    println!("listening on {}", config.listen_address);
    axum::serve(listener, lightsoft_pubsub::app(state)).await
}
