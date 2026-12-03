use tokio::net::TcpListener;

const LISTEN_ADDRESS: &str = "0.0.0.0:8080";

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let listener = TcpListener::bind(LISTEN_ADDRESS).await?;
    println!("listening on {LISTEN_ADDRESS}");
    axum::serve(listener, lightsoft_pubsub::app()).await
}
