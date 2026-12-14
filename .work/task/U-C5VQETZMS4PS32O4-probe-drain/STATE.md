---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - Every trust-probe exit (a changed key, an unknown key refused, an unknown key given up) waits for its endpoint to go idle before it emits its event.
  - The refusal retry window after a probe carries across Forget then Connect, so the reconnect that follows retries `CONNECTION_REFUSED` as the trusted path does.
  - A deterministic unit test beside `reconnecting_after_trust_does_not_hold_two_places_and_retries_refusal` pins each exit, and fails with the wait or the carried window removed.
---

# task/probe-drain

## Purpose
Ensure every trust-probe exit drains its QUIC endpoint before reporting its event and carries the post-probe `CONNECTION_REFUSED` retry window across `Forget` and `Connect`, so a reconnect right after a refused, changed-key, or given-up probe is not declined as full while the server finishes freeing the probe's place.

## Scope
In: `core/src/net/client.rs` (`drive`, `session`, `join`, `Joining`, `drain_probe`, `ProbeRetry`), `core/src/shared.rs` (`Shared::try_next_command`), and deterministic unit tests beside `reconnecting_after_trust_does_not_hold_two_places_and_retries_refusal`.
Out: Server admission, protocol changes, new server-starting tests.

## Context & constraints
- D-76SZGSFVJWX72H5A, D-WKXBE4UQWRSC7MZS, D-PGXHPDFUMPM7NPDX, D-LXIQ4QTCORFCS2HI, L-VW2O3TL4FQFTGS4G.
- No new server-starting tests; no waits added to make tests pass; wall-clock markers kept clean for `wall-check.sh`.

### Origin
Promoted from backlog: B-R3AMA3BMODYYJ4LU A trust probe's every exit drains, and the refusal retry outlives Forget

### Why
A rejoin right after an orderly end is admitted by construction (D-76SZGSFVJWX72H5A), and a decline names the true reason (D-WKXBE4UQWRSC7MZS). `50d9573b` made that hold after a trusted probe only: a probe refused, left on a changed key, or given up still drops its endpoint without draining it, and the reconnect after Forget starts with no refusal retry, so a one-seat server can decline it as full while the server still holds the probe's place (D-PGXHPDFUMPM7NPDX: a changed key is refused, forgotten and re-probed).

### Done-when
- Every trust-probe exit (a changed key, an unknown key refused, an unknown key given up) waits for its endpoint to go idle before it emits its event.
- The refusal retry window after a probe carries across Forget then Connect, so the reconnect that follows retries `CONNECTION_REFUSED` as the trusted path does.
- A deterministic unit test beside `reconnecting_after_trust_does_not_hold_two_places_and_retries_refusal` pins each exit, and fails with the wait or the carried window removed.

### Notes
- Overarching review 48, finding 1. Exits: `core/src/net/client.rs#join` (`Judgement::Changed`) and `#session` (`trust_answered` returning `Some(false)` or `None`); the reconnect starts in `#drive` with `probe = None`.
- The server holds the place in `server/src/session.rs#serve_session` until `pending.establish()` wakes; a lost close holds it until the idle timeout or `content_patience_ms`.


## Next
Ready for unit review and merge.

## Evidence
- `core/src/net/client.rs` & `core/src/shared.rs`:
  - Every trust-probe exit (`Judgement::Changed`, `trust_answered` `Some(true)`/`Some(false)`/`None`) awaits `endpoint.wait_idle().await` in `drain_probe` before emitting its event or reconnecting, and records a `GOODBYE_TIMEOUT` `ProbeRetry` window scoped to `address` that survives `Command::Forget`.
  - `join` opens a fresh `Endpoint` inside the `CONNECTION_REFUSED` retry loop and drops refused endpoints, so a re-probe after retried refusals never waits out a refused handshake's ~3 s initial close timer (`L-VW2O3TL4FQFTGS4G`). Retries use capped exponential backoff (`PROBE_RETRY_INITIAL_BACKOFF = 10 ms`, doubling up to `PROBE_RETRY_MAX_BACKOFF = 200 ms`), keeping worst-case concurrent draining endpoints bounded to 15 attempts over `GOODBYE_TIMEOUT` (2 s) instead of ~200.
  - `session` checks `disconnect_queued(shared)` (via `Shared::try_next_command`) before consuming `probe_retry` or polling `join`, so `Command::Disconnect` arriving during `drain_probe` after `Command::Trust(true)` ends cleanly with `Event::Closed` without sending an undrained `Initial` and preserves `probe_retry`.
- Deterministic unit tests in `core/src/net/client.rs` (sharing `spawn_probe_holding_server` with `reconnecting_after_trust_does_not_hold_two_places_and_retries_refusal`; drain ordering verified via a `#[cfg(test)]` `probe_hook` that synchronously attaches a real QUIC connection to the probe endpoint before `wait_idle` and checks `open_before`/`open_after` with zero timing races):
  - `changed_key_probe_drains_and_carries_refusal_retry_across_forget` (0.260 s)
  - `refused_unknown_key_probe_drains_and_carries_refusal_retry` (0.263 s)
  - `given_up_unknown_key_probe_drains_and_carries_refusal_retry` (0.257 s)
  - `reprobe_after_refusal_retries_drains_own_endpoint_only` (0.246 s)
  - `disconnect_during_trust_drain_preserves_probe_retry_and_sends_no_initial` (0.149 s)
  - `probe_retry_does_not_apply_to_another_address` (0.112 s)
  - `probe_retry_backoff_is_bounded_over_goodbye_window` (pure computation, no sleeping)
- Fail-first fault-injection checks:
  - Removing `endpoint.wait_idle().await` from `drain_probe`: all 3 probe-exit tests failed in 0.016–0.019 s (`client reported Changed/Refused/Closed before its probe endpoint went idle`).
  - Skipping `drain_probe` on the `Joining::Changed` exit: `changed_key_probe_drains_and_carries_refusal_retry_across_forget` failed fast in 5.010 s via `ProbeObserver::wait_hold_entered`'s 5 s hang guard (`timed out waiting for drain_probe to enter wait_idle: Elapsed(())`).
  - Moving `open_endpoint` outside the retry loop: `reprobe_after_refusal_retries_drains_own_endpoint_only` failed in 3.135 s (`re-probe endpoint carried 3 open connections into drain_probe (refused handshakes leaked)`).
  - Removing `disconnect_queued(shared)`: `disconnect_during_trust_drain_preserves_probe_retry_and_sends_no_initial` failed in 0.134 s (`expected AwaitingContent after preserved probe_retry, got Declined(ServerFull)`).
  - Removing `.filter(|retry| retry.address == address)`: `probe_retry_does_not_apply_to_another_address` failed in 2.145 s (`different address must not retry CONNECTION_REFUSED`).
- Stress run: `cargo nextest run -p mork-core --lib` on the 3 probe-exit tests with `--stress-count 30`: 30/30 iterations passed (90/90 runs) in 9.470 s; the 3 new tests with `--stress-count 10`: 10/10 iterations passed in 3.445 s.
- `mise x -- mise run check`: passed in 20 s of 60 s budget (format, clippy, C/shell/actionlint, wall check, content/JS typecheck).
- `timeout 10m mise x -- mise run test`: passed in 91 s of 151 s budget (unmeasured on build host; 1122 Rust tests, 222.6 test-seconds, no new server-starting tests).
- `chirp /home/agent1/.claude/skills/dev-proc/scripts/dev-proc.janet check`: passed.
- Merged at 5f2810b3 after carbon's verify (merge) over three rounds. Branch CI 49221041055 passed (check 56 s, suite 111 s); counted suite 114 s of 151 on the measuring host (other CPU 2.5 %) after one run stopped with no reason given; merged result check 24 s, suite 93 s unmeasured.

## Harvest
- [x] learning (L-6O73CHXF4XXRWPYQ): bounded transient per-retry endpoint cost on `CONNECTION_REFUSED` — each refused attempt opens a fresh `Endpoint` whose closed connection drains for ~3 s in Quinn; capped exponential backoff (`10 ms` doubling to `200 ms`) bounds worst-case concurrent draining endpoints over the 2 s `GOODBYE_TIMEOUT` window to 15 attempts (vs ~200 flat-10 ms), preserving fast 10–30 ms recovery for the post-probe release race; no hot-path work and no remaining gaps.

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 implemented probe drain on all trust-probe exits, carried refusal retry across Forget/Connect, verified with 3 deterministic unit tests and fault injection; check (29 s) and suite (94 s) passed
- 2026-12-14 addressed unit review findings: isolated retry endpoints in `join`, replaced 50 ms latency drain check with deterministic `probe_hook` ordering check (30x stress clean), handled `Disconnect` during `drain_probe`, pinned same-address scoping, shared `spawn_probe_holding_server`; check (23 s) and suite (86 s) passed
- 2026-12-14 addressed re-review findings: capped exponential backoff for post-probe `CONNECTION_REFUSED` retries (10 ms doubling to 200 ms) with pure-computation unit test, 5 s hang guard on `ProbeObserver::wait_hold_entered` verified fail-fast, added `core/src/shared.rs` to Scope and updated `perf:`; check (20 s) and suite (91 s) passed
- 2026-12-14 phase execute → finalize
