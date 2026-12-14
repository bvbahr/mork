---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - '`Staged` carries its `Endpoint` alongside the connection through `welcome`.'
  - Cancelling `join()` before connecting (including during post-probe `CONNECTION_REFUSED` backoff) preserves an unexpired `probe_retry`.
  - Any mid-`join` or mid-`welcome` `Command::Disconnect` closes the live connection, awaits `endpoint.wait_idle()`, and sets `ProbeRetry` before emitting `Event::Closed`.
  - Deterministic unit tests beside `disconnect_during_trust_drain_preserves_probe_retry_and_sends_no_initial` pin the mid-`join` and mid-`welcome` cancellation paths.
  - A Command::Disconnect during join (before and after the connection opens) and during welcome closes the connection, drains its endpoint and keeps an unexpired probe retry before Event::Closed, each pinned by a deterministic unit test that fails first
  - check, the suite and dev-proc check pass; servers.txt unchanged
---

# task/join-cancel

## Purpose
A join cancelled mid-join or mid-welcome ends like every other exit: the connection closed, its endpoint drained and the refusal-retry window kept, so an immediate rejoin is never falsely declined as full.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-2JUR5B2T5TQEP7AL Drain QUIC connection and preserve probe_retry on mid-join or mid-welcome disconnect

### Why
Overarching review 49 (finding 1): cancelling an in-progress join with `Command::Disconnect` during `join()` or `welcome()` in `core/src/net/client.rs` consumes `probe_retry` and drops the QUIC connection without closing/draining or opening a refusal-retry window, emitting `Event::Closed` while `server/src/session.rs#serve_session` still holds `Active`. On a 1-seat or at-capacity server, an immediate `Command::Connect` to the same address hits `CONNECTION_REFUSED` with `retry_until == None` and falsely declines with `Decline::ServerFull`. That breaks `D-76SZGSFVJWX72H5A` (a rejoin right after an orderly end is admitted by construction) and `D-WKXBE4UQWRSC7MZS` (a decline must name the true reason, and the server was not full), leaving open the false-`ServerFull` race that `50d9573b` and `5f2810b3` closed on the sibling exits.

### Done-when
- `Staged` carries its `Endpoint` alongside the connection through `welcome`.
- Cancelling `join()` before connecting (including during post-probe `CONNECTION_REFUSED` backoff) preserves an unexpired `probe_retry`.
- Any mid-`join` or mid-`welcome` `Command::Disconnect` closes the live connection, awaits `endpoint.wait_idle()`, and sets `ProbeRetry` before emitting `Event::Closed`.
- Deterministic unit tests beside `disconnect_during_trust_drain_preserves_probe_retry_and_sends_no_initial` pin the mid-`join` and mid-`welcome` cancellation paths.

### Notes
- `CoreApi::disconnect` (`capi/src/state.rs:1707-1728`) accepts `Command::Disconnect` across `Connecting`, `Trusting`, `AwaitingContent`, and `Connected`.
- Three sibling exits already coordinate close or drain before `Event::Closed`: `Connected` (`core/src/net/client.rs:679-681`) and `AwaitingContent` (`:495-499`) send `Message::Bye` and call `await_server_close` (`:717-736`), and `Trusting` (`:253-264`, fixed in `5f2810b3`) closes the probe connection, awaits `drain_probe` (`:204-211`), and preserves `probe_retry` when `Command::Disconnect` arrives while `drain_probe` is awaiting (`:223-226`).
- Cancel during `join()` (`core/src/net/client.rs:227-237`): `:227` unconditionally calls `probe_retry.take()` before `select!` polls `join(shared, link, address, retry_until)` against `disconnect_asked(shared)`, wiping any unexpired `ProbeRetry` window if cancelled during post-probe backoff (`:351`) or before connecting. If `join` has already opened a QUIC connection (`:336-405`), cancelling drops `connection` and `endpoint` synchronously without `close(&connection, CloseCode::Done)`, without `endpoint.wait_idle().await` (contrast `AtContentStage::leave` in `core/src/net/test_peers.rs:136-139`), and without setting `probe_retry`, while `serve_session` (`server/src/session.rs:42-75`) still holds `Active`.
- Cancel during `welcome()` (`core/src/net/client.rs:274-281`): `join()` already dropped its `Endpoint` handle when returning `Joining::Staged` (`:406-407`), and `content_held` already sent `Message::Join` (`:486`). Cancelling `welcome(shared, staged)` in `select!` drops `staged.connection` synchronously with no `Bye`, no `wait_idle()`, and no `probe_retry`, while the server is admitting or welcoming the seat and holding `Active` (`server/src/session.rs:58-75`).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
