# Feature: Self-hosted WebSocket pub/sub server

## Objective
Replace Azure Web PubSub (free tier, 20 concurrent connections) with a self-hosted Rust server on a VPS.

## Problem / Why
Projects need server-to-browser events. Azure free tier caps at 20 concurrent connections; upgrading is not an option today.

## Scope
- Backend is the only publisher; browsers only listen.
- `sendToAll` per hub only (no groups, no per-user messages for now).

## API contract
- `POST /api/hubs/{hub}/publish` — backend, `Authorization: Bearer <API_KEY>`, body `{ "event": string, "data": any }`.
- `GET /ws/{hub}?token=<jwt>` — browser WebSocket upgrade; JWT (HS256, shared secret) carries the allowed `hub` and `exp`.
- `GET /health` — liveness.

## Constraints
- Stack: tokio + axum + `tokio::sync::broadcast` per hub.
- TLS terminated by a reverse proxy (Caddy).
- TDD: ON (source: user global CLAUDE.md). Runner: `cargo test`.
- Delivery strategy: ask-on-risk.

## Tasks
- [x] T1 Scaffold project + `GET /health` (route: inline; TDD red→green observed; cargo test/clippy/fmt pass)
- [x] T2 Hub registry: get-or-create broadcast channel per hub, publish, subscribe (route: inline; RED→GREEN→REFACTOR observed; 6 tests)
- [x] T3 Publish endpoint with API key auth (route: delegated writer, trigger: 2+ non-trivial files; RED→GREEN observed; 7 tests; parent fixed serialize error 400→500)
- [x] T4 Client JWT validation (hub + exp) (route: delegated writer; RED→GREEN observed; 7 tests; jsonwebtoken 12 rust_crypto; secret ≥32 bytes)
- [x] T5 WebSocket endpoint: forward hub events, ping/pong heartbeat, lagged handling (route: delegated writer, trigger: 2+ non-trivial files; RED→GREEN observed; 12 tests; untested: 1 KiB incoming limit, 10 s send timeout)
- [x] T5b Fix accepted T5 review findings R3-001, R3-002, R3-003 (route: inline, one non-trivial source file; RED observed for R3-001 and R3-002, both real bugs; R3-003 test checked by removing the limit)
- [x] T6 Config from env, Dockerfile, Caddy example, README (route: delegated writer, trigger: 2+ non-trivial files; RED→GREEN observed; 7 tests; local Docker stack smoke-tested by the parent: health, publish → browser event, 401, non-root, stop in ~1 s; Caddyfile validated; real TLS issuance and README browser snippet not executed)

## Acceptance criteria
- Backend publishes once; every browser connected to that hub receives the event.
- Invalid API key → 401; invalid/expired/mismatched-hub JWT → 401.
- `cargo test`, `cargo clippy -- -D warnings`, `cargo fmt --check` pass.

## Progress
- Rust toolchain installed via `brew install rustup` (keg-only: `/opt/homebrew/opt/rustup/bin` must be on PATH).
- T1: commit 8a5cc6e; review risk medium (slice_budget_reached, Cargo.lock counted) → granted → approved & acknowledged (lineage review-5c99c308572295d9). Next reviewed boundary: 8a5cc6e.
- T2: hub registry with idle-hub cleanup on publish; std RwLock (never held across .await).
- T2 commit b9e2933: review assess medium, under_budget (pending in slice from boundary 8a5cc6e).
- T3 commit cd67568 (+ 7cb4856 untrack .atl tooling cache): slice 8a5cc6e..7cb4856 review medium, slice_budget_reached → granted → approved & acknowledged (lineage review-cd406fdc6356f85a). Next reviewed boundary: 7cb4856.
- T4 commit 178ad60: review medium, slice_budget_reached → granted → approved & acknowledged (lineage review-3f1db82483ccd4c7). Next reviewed boundary: 178ad60.
- T5 commit ae527f6: review medium, slice_budget_reached → granted → approved & acknowledged (lineage review-afeb96b8ab4e82d7). Next reviewed boundary: ae527f6.
- T5 advisory findings, accepted by the user and fixed in T5b: (R3-001) unbiased select may pick the heartbeat tick over a buffered pong and drop a live client; (R3-002) close handshake reply may not be flushed on client close, unproved; (R3-003) 1 KiB incoming limit has no test.
- Advisory findings of the T1-T4 reviews were not captured: the output was filtered to its outcome, so any non-blocking notes are unknown.
- Still untested: 10 s send timeout.
- T5b commit 53eeadf: review medium, under_budget (pending in slice from boundary ae527f6).
- T6 commit dcb6f2e: slice ae527f6..dcb6f2e (T5b + T6) review medium, slice_budget_reached → granted → approved & acknowledged (lineage review-3e04c984a7e719e8). Next reviewed boundary: dcb6f2e.
- T6 advisory findings, not accepted or fixed: (R3-001) config tests do not assert the secrets reach Config, nor the exact 32-byte boundary; (R3-002) a non-Unicode PUBSUB_LISTEN_ADDRESS silently falls back to the default; (R3-003) a client flooding frames can delay its own session only.
- Next: all tasks done. User decides on the T6 findings, merge to main, remote repository and VPS deployment.
