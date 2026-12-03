//! `GET /ws/{hub}?token=<jwt>`: streams a hub's events to a browser.
//!
//! Clients only listen; anything they send is treated as a sign of life.

use std::time::Duration;

use axum::{
    body::Bytes,
    extract::{
        Path, Query, State, WebSocketUpgrade,
        ws::{CloseFrame, Message, WebSocket, close_code},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use tokio::{
    sync::broadcast::{Receiver, error::RecvError},
    time::{Instant, Interval, MissedTickBehavior, interval_at, timeout},
};

use crate::{AppState, hub_name::is_valid_hub_name, hub_registry::HubMessage};

/// A stalled client must not hold a session open forever.
const SEND_TIMEOUT: Duration = Duration::from_secs(10);
/// Clients never need to send data, so anything large is abuse.
const MAX_INCOMING_BYTES: usize = 1024;
const LAGGED_CLOSE_REASON: &str = "missed events, reconnect to resync";

#[derive(Deserialize)]
pub struct ConnectQuery {
    token: Option<String>,
}

#[derive(PartialEq, Eq)]
enum SessionFlow {
    Continue,
    End,
}

/// Authorizes the client, then upgrades the connection and forwards hub events.
pub async fn connect(
    upgrade: WebSocketUpgrade,
    State(state): State<AppState>,
    Path(hub): Path<String>,
    Query(query): Query<ConnectQuery>,
) -> Response {
    if let Err(status) = authorize(&state, &hub, query.token.as_deref()) {
        return status.into_response();
    }
    // Subscribing before the upgrade means nothing published once the
    // client sees the connection open can be missed.
    let hub_messages = state.registry().subscribe(&hub);
    let heartbeat_interval = state.heartbeat_interval();
    upgrade
        .max_message_size(MAX_INCOMING_BYTES)
        .max_frame_size(MAX_INCOMING_BYTES)
        .on_upgrade(move |socket| Session::new(socket, hub_messages, heartbeat_interval).run())
}

fn authorize(state: &AppState, hub: &str, token: Option<&str>) -> Result<(), StatusCode> {
    if !is_valid_hub_name(hub) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let token = token.ok_or(StatusCode::UNAUTHORIZED)?;
    state
        .client_tokens()
        .validate(token, hub)
        .map_err(|_| StatusCode::UNAUTHORIZED)
}

struct Session {
    socket: WebSocket,
    hub_messages: Receiver<HubMessage>,
    heartbeat: Interval,
    heard_from_client: bool,
}

impl Session {
    fn new(
        socket: WebSocket,
        hub_messages: Receiver<HubMessage>,
        heartbeat_interval: Duration,
    ) -> Self {
        // The first tick of a plain interval is immediate, which would
        // flag a brand new connection as silent.
        let mut heartbeat = interval_at(Instant::now() + heartbeat_interval, heartbeat_interval);
        heartbeat.set_missed_tick_behavior(MissedTickBehavior::Delay);
        Self {
            socket,
            hub_messages,
            heartbeat,
            heard_from_client: true,
        }
    }

    async fn run(mut self) {
        while self.next_step().await == SessionFlow::Continue {}
    }

    async fn next_step(&mut self) -> SessionFlow {
        // Order matters: a pong already received must count before the heartbeat
        // judges the client, and a busy hub must not starve either of them.
        tokio::select! {
            biased;
            incoming = self.socket.recv() => self.register_incoming(incoming).await,
            _ = self.heartbeat.tick() => self.ping_or_give_up().await,
            received = self.hub_messages.recv() => self.forward(received).await,
        }
    }

    async fn forward(&mut self, received: Result<HubMessage, RecvError>) -> SessionFlow {
        match received {
            Ok(message) => self.send(Message::Text(message.as_ref().into())).await,
            Err(RecvError::Lagged(_)) => self.close_so_client_resyncs().await,
            Err(RecvError::Closed) => SessionFlow::End,
        }
    }

    async fn register_incoming(
        &mut self,
        incoming: Option<Result<Message, axum::Error>>,
    ) -> SessionFlow {
        match incoming {
            Some(Ok(Message::Close(_))) => self.finish_closing_handshake().await,
            Some(Err(_)) | None => SessionFlow::End,
            Some(Ok(_)) => {
                self.heard_from_client = true;
                SessionFlow::Continue
            }
        }
    }

    /// The close reply is only queued when the close frame is read; reading once
    /// more flushes it, so browsers see a clean closure instead of a reset.
    async fn finish_closing_handshake(&mut self) -> SessionFlow {
        let _ = timeout(SEND_TIMEOUT, self.socket.recv()).await;
        SessionFlow::End
    }

    async fn ping_or_give_up(&mut self) -> SessionFlow {
        if !self.heard_from_client {
            return SessionFlow::End;
        }
        self.heard_from_client = false;
        self.send(Message::Ping(Bytes::new())).await
    }

    async fn close_so_client_resyncs(&mut self) -> SessionFlow {
        let frame = CloseFrame {
            code: close_code::AGAIN,
            reason: LAGGED_CLOSE_REASON.into(),
        };
        self.send(Message::Close(Some(frame))).await;
        SessionFlow::End
    }

    async fn send(&mut self, message: Message) -> SessionFlow {
        match timeout(SEND_TIMEOUT, self.socket.send(message)).await {
            Ok(Ok(())) => SessionFlow::Continue,
            Ok(Err(_)) | Err(_) => SessionFlow::End,
        }
    }
}
