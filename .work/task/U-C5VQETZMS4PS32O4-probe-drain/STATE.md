---
phase: execute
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
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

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
