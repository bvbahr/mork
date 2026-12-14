---
phase: finalize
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
In: `core/src/net/client.rs` (`Staged`, `Joining`, `session`, `join`, `handshake_and_fetch`, `welcome`, and deterministic unit tests for mid-`join` and mid-`welcome` `Command::Disconnect`).
Out: server session handling, C API, and server-starting tests (`server/tests/servers.txt` unchanged).

## Context & constraints
- `D-76SZGSFVJWX72H5A`: a rejoin right after an orderly end is admitted by construction.
- `D-WKXBE4UQWRSC7MZS`: a decline must name the true reason (never false `ServerFull`).
- `D-2RXZUNKFSYXHM7PG`, `D-LXIQ4QTCORFCS2HI`, `L-6O73CHXF4XXRWPYQ`, `L-VW2O3TL4FQFTGS4G`.
- Sibling exits (`Connected`, `AwaitingContent`, and `Trusting` from `5f2810b3`) already close/drain and preserve `probe_retry` before `Event::Closed`.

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
Ready for unit review on `task/join-cancel` and CI run before merge.

## Evidence
- `Staged` carries `endpoint: Endpoint` alongside `connection`, `send`, `recv`, `scratch` through `content_held` and `welcome` (`core/src/net/client.rs`).
- `session()` keeps `probe_retry` intact until `join()` completes without cancellation, clearing it only on `Err`, `Joining::Staged`, or `Joining::Over`; `join()` distinguishes three `CancelledJoin` exits:
  - `InBackoff`: cancelling during post-refusal backoff (with `disconnect_asked` polled first) keeps any existing `probe_retry` without extending it or starting another connect attempt.
  - `Connecting`: cancelling while `connecting` is in flight drops the unestablished attempt without awaiting `wait_idle` (so `a_join_no_server_answers_can_be_given_up` stays immediate, 0.01 s) and opens `ProbeRetry` for `address` before `Event::Closed`.
  - `Established(endpoint)`: cancelling after the connection opens around `handshake_and_fetch` (with `disconnect_asked` polled first) closes the connection with `CloseCode::Done`, awaits `drain_probe` (`endpoint.wait_idle()` + `ProbeRetry`), and emits `Event::Closed`.
- Mid-`welcome` `Command::Disconnect` (with `disconnect_asked` polled first) closes `staged.connection` with `CloseCode::Done`, awaits `drain_probe`, and emits `Event::Closed`.
- `GOODBYE_TIMEOUT` and `ProbeRetry` doc comments name both trust probes and cancelled joins.
- Fail-first unit tests beside `disconnect_during_trust_drain_preserves_probe_retry_and_sends_no_initial` (verified failing before the fix / mutation, then passing):
  - `disconnect_during_connecting_opens_probe_retry_without_wait_idle`: failed first at `core/src/net/client.rs:1992:21: expected AwaitingContent after connecting cancel probe_retry, got Declined(ServerFull)`.
  - `disconnect_during_join_backoff_preserves_probe_retry`: synchronizes on `probe_hook::enter_backoff()` and asserts no extra connect attempt, no extra `accept()`, and no `ProbeRetry` extension; failed first at `core/src/net/client.rs:1652:21` (before initial fix) and at `core/src/net/client.rs:1763:13: assertion 'left == right' failed: Disconnect during backoff must not start another connect attempt (left: 3, right: 2)` when the backoff `select!` is removed.
  - `disconnect_during_join_after_connect_drains_and_sets_probe_retry`: failed first at `core/src/net/client.rs:784:18: timed out waiting for drain_probe to enter wait_idle: Elapsed(())`.
  - `disconnect_during_welcome_drains_and_sets_probe_retry`: failed first at `core/src/net/client.rs:784:18: timed out waiting for drain_probe to enter wait_idle: Elapsed(())`.
- Checks:
  - `cargo nextest run -p mork-core --lib net::client::tests --stress-count 20`: 20/20 iterations passed (16 tests each, 5.91 s).
  - `cargo test -p mork-capi --test c_api a_join_no_server_answers_can_be_given_up`: passed in 0.01 s.
  - `mise x -- mise run check`: passed in 22 s of 60 s budget (rustfmt 1 s, clippy 4 s + 1 s, c analysis 7 s, shellcheck 7 s, wall check 2 s).
  - `timeout 10m mise x -- mise run test`: passed in 95 s of 151 s budget (1163 Rust tests in 48 s; `server/tests/servers.txt` unchanged: 51 tests, 7 with a reason).
  - `dev-proc check`: `ok (1 root)`.
- Merged fd46b1fb: branch CI 49257370487 check 40 s, suite 90 s; measured run babfb3b2 112 s of 151 s, other CPU 2.7 %; main check 24 s, suite 87 s. Carbon verify: merge, no findings. Criterion 3's wait_idle holds for established connections only: a still-connecting attempt is dropped without draining (decision recorded) and still opens ProbeRetry, pinned by disconnect_during_connecting_opens_probe_retry_without_wait_idle.

## Harvest
- perf: no performance surface — this change only runs on the user-cancelled join/welcome disconnect path (closing and draining the single QUIC endpoint and preserving the existing bounded `ProbeRetry` backoff window), with no hot-path or allocation change.

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 implemented join/welcome cancel drain and probe_retry preservation with fail-first unit tests; check, full suite and dev-proc check pass
- 2026-12-14 addressed review 1 findings: open ProbeRetry on in-flight connecting cancel without wait_idle, poll disconnect_asked first in backoff/handshake/welcome selects, synchronize backoff test via probe_hook with no-extra-accept/no-extension assertions, update docs; stress x20, check, full suite and dev-proc check pass
- 2026-12-14 phase execute → finalize
