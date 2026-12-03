# lightsoft-pubsub

A small self-hosted WebSocket pub/sub server. Your backend publishes an event over HTTP, and every browser connected to that hub receives it. It replaces Azure Web PubSub for projects that outgrow its free tier.

## Quick start

1. Set the two required secrets (generate each with `openssl rand -hex 32`).
2. Run the server.
3. From another terminal, check that it answers: `curl http://localhost:8080/health` prints `ok`.

```bash
export PUBSUB_API_KEY=$(openssl rand -hex 32)
export PUBSUB_JWT_SECRET=$(openssl rand -hex 32)
cargo run --release
```

## How it works

```text
backend --POST /api/hubs/{hub}/publish (API key)--> server --WebSocket--> browsers
                                                       ^
browser --GET /ws/{hub}?token=<jwt, signed by backend>-+
```

- The **backend** is the only publisher. It authenticates with the API key.
- **Browsers** only listen. They authenticate with a short-lived JWT that your backend signs with the shared secret.
- A **hub** is a named channel (1 to 64 characters: letters, digits, `-`, `_`). It exists while someone is subscribed.

## API

| Method and path | Caller | Auth | Success | Errors |
|---|---|---|---|---|
| `GET /health` | anyone | none | `200 ok` | n/a |
| `POST /api/hubs/{hub}/publish` | backend | `Authorization: Bearer <API key>` | `202 {"delivered": n}` | `401` bad or missing key, `400` invalid hub name or malformed JSON, `415` body is not `application/json`, `422` `event` missing, `500` internal error |
| `GET /ws/{hub}?token=<jwt>` | browser | JWT in query string | `101` upgrade | `401` token missing, invalid, expired or issued for another hub, `400` invalid hub name |

Publish body: `{ "event": "string", "data": <any JSON> }`. Browsers receive the same JSON as one text message: `{"event": "...", "data": ...}`. `delivered` is the number of connections the event was handed to.

### Client token (JWT)

| Part | Value |
|---|---|
| Algorithm | HS256, signed with `PUBSUB_JWT_SECRET` |
| `hub` claim | The one hub this token may join. Must equal the hub in the URL |
| `exp` claim | Expiry in seconds since the epoch. Required |

### Connection behavior

- The server pings every 30 seconds and drops clients that do not answer. Browsers reply to pings automatically.
- A client that falls too far behind is closed with code `1013` so it can reconnect and resync.
- Clients should not send data. Messages larger than 1 KiB close the connection.

## Configuration

| Variable | Required | Default | Notes |
|---|---|---|---|
| `PUBSUB_API_KEY` | yes | none | Non-empty. Backends present it to publish |
| `PUBSUB_JWT_SECRET` | yes | none | At least 32 bytes. Signs and verifies browser tokens |
| `PUBSUB_LISTEN_ADDRESS` | no | `0.0.0.0:8080` | Socket address to bind |

The server exits with a message naming the variable when one is missing or invalid. Messages never print the values.

## Backend example (Node 22)

Sign a token for your user (hand it to the browser) and publish an event. No dependencies.

```js
import { createHmac } from "node:crypto";

const PUBSUB_URL = "https://pubsub.example.com";
const TOKEN_LIFETIME_SECONDS = 60;

const base64Url = (value) => Buffer.from(JSON.stringify(value)).toString("base64url");

export function signClientToken(hub) {
  const header = base64Url({ alg: "HS256", typ: "JWT" });
  const exp = Math.floor(Date.now() / 1000) + TOKEN_LIFETIME_SECONDS;
  const unsigned = `${header}.${base64Url({ hub, exp })}`;
  const signature = createHmac("sha256", process.env.PUBSUB_JWT_SECRET)
    .update(unsigned)
    .digest("base64url");
  return `${unsigned}.${signature}`;
}

export async function publish(hub, event, data) {
  const response = await fetch(`${PUBSUB_URL}/api/hubs/${hub}/publish`, {
    method: "POST",
    headers: {
      authorization: `Bearer ${process.env.PUBSUB_API_KEY}`,
      "content-type": "application/json",
    },
    body: JSON.stringify({ event, data }),
  });
  if (response.status !== 202) throw new Error(`publish failed: ${response.status}`);
  return response.json(); // { delivered: n }
}
```

Expose `signClientToken` through your own authenticated endpoint, for example `GET /api/pubsub-token?hub=orders`. Decide there which hubs the current user may join.

## Browser example

Three rules matter here:

1. **Fetch a fresh token on every reconnect.** Tokens are short-lived, so reusing the old one fails with `401`.
2. **Back off between attempts**, so an outage does not become a reconnect storm.
3. **Reload your data after reconnecting.** Events published while you were disconnected are never replayed.

```js
const MIN_DELAY_MS = 1_000;
const MAX_DELAY_MS = 30_000;

export function listen(hub, onEvent, onResync) {
  let delay = MIN_DELAY_MS;
  let stopped = false;
  let socket;

  async function connect() {
    if (stopped) return;
    try {
      const { token } = await (await fetch(`/api/pubsub-token?hub=${hub}`)).json();
      if (stopped) return; // stopped while the token was loading
      socket = new WebSocket(`wss://pubsub.example.com/ws/${hub}?token=${token}`);
    } catch {
      return scheduleReconnect();
    }
    socket.onopen = () => {
      delay = MIN_DELAY_MS;
      onResync(); // refetch data: events from the gap were missed
    };
    socket.onmessage = (message) => {
      const { event, data } = JSON.parse(message.data);
      onEvent(event, data);
    };
    socket.onclose = scheduleReconnect;
  }

  function scheduleReconnect() {
    if (stopped) return;
    setTimeout(connect, delay + Math.random() * delay * 0.2);
    delay = Math.min(delay * 2, MAX_DELAY_MS);
  }

  connect();
  return () => {
    stopped = true;
    socket?.close();
  };
}
```

```js
const stop = listen("orders", (event, data) => render(event, data), loadOrders);
```

## Deployment (VPS with Docker)

The compose file runs the server behind Caddy, which obtains and renews the TLS certificate. The server is not published on the host; only Caddy is.

1. Point a DNS `A` record for your domain at the VPS and open ports 80 and 443.
2. Replace `pubsub.example.com` in `deploy/Caddyfile` with your domain.
3. Create the secrets file:
   ```bash
   cp deploy/.env.example deploy/.env
   # edit deploy/.env: set each value to the output of `openssl rand -hex 32`
   ```
4. Start it:
   ```bash
   docker compose -f deploy/compose.yaml up -d --build
   curl https://your-domain/health   # ok
   ```

Notes:

- `deploy/.env` is git-ignored. Keep it that way.
- Caddy access logs are off on purpose. The browser token travels in the URL query string, so logging URLs would write live tokens to disk. Keep them off unless you strip the query.
- Logs of the server itself: `docker compose -f deploy/compose.yaml logs pubsub`.

## Limits

| Limit | What it means for you |
|---|---|
| In-memory | A restart drops every connection and hub. Clients must reconnect |
| Single instance | No clustering. Two instances would not share events |
| No history or replay | Missed events are gone. Refetch your data after every reconnect |
| `sendToAll` only | Every subscriber of a hub gets every event. No groups, no per-user messages |
| Expiry checked at connect only | An open connection stays open after its token expires. Rotate the secret and restart to cut everyone off |
| API key is backend-only | Never ship `PUBSUB_API_KEY` to a browser or a client bundle. Browsers get JWTs only |

## Development

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## License

[MIT](LICENSE)
