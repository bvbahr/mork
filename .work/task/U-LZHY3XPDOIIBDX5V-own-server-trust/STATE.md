---
phase: finalize
parent: U-EX6NCONVBB2LK22F
owner:
  - BR
  - claude
created: 2026-12-17
success_criteria:
  - '`mise run run` never asks to trust the server its harness started'
  - A server the player did not start still asks, and a changed key at a pinned address is still refused, vouched for or not
---

# task/own-server-trust

## Purpose
Whoever starts a server, the harness's play today and the client's single-player launcher later, knows its key and
vouches for it, so the player is not asked to trust their own server.

## Scope
In: the client takes the key its launcher vouches for (`--trust-key <fingerprint>`), carried through the C API's
config to the core's trust judgement; a join to an address with no pin whose server offers that key is trusted for the
client's life without asking and without pinning, since a child's loopback port changes each run; `harness run play`
passes the key its server logs (`Server::logged_key`), and refuses to start the client when the server logged none.
The C side passes the flag's text as it is (null for none); the core parses it at init and refuses a malformed one
(`MorkResult::BadArgument`). The comments the vouch makes false (`core/src/net/trust.rs` `Judgement::Unknown`,
`core/src/net/client.rs` `Joining::Unknown`, `capi/src/state.rs` `MorkConfig`) are corrected with it.
Out: the client starting its own server (single-player, survival-loop); trusting any key at a pinned address.

## Tests
- Core, in `core/src/net/client.rs`'s trust tests (no new server): no pin and the offered key vouched for joins with
  no `Event::Trust` and writes no pin; another key pinned and the offered key vouched for is still `Verdict::Changed`.
- `client_test` step 8 (`tools/harness/src/run/client_test.rs`) passes `--trust-key` with the changed key and still
  expects the refusal: a pin judges before the vouch, end to end.
- window_ui's trust phases keep proving that a server not vouched for asks.
- The first criterion is also shown by the owner's `mise run run`.

## Context & constraints
- D-PGXHPDFUMPM7NPDX: trust on first use, pinned per address; a changed key is refused, never accepted from the prompt.
  A pin judges before the vouch: a pinned address whose key differs is still refused. Amended on main for the vouch
  (owner, 2026-12-17); its refs gain the code that carries the vouch at the merge.
- Play's player folder keeps a pin for each earlier run's port, all of play's one key; were play's server data reset, a
  port matching an old pin would be refused though vouched for, as pins judge first.
- D-B55FU43Y54ZJ5EEM: single-player runs the server as a child on loopback; the vouch is what that launcher will pass.
- window_ui's trust phases (`tools/harness/src/run/window_ui.rs`) keep checking the prompt for a server not vouched for.
- Suite at budget (151 of 151 s): extend existing tests, no new server or scenario.

### Origin
Promoted from backlog: B-BBB26RYES4MQHNOY Joining one's own server never asks to trust its key

### Why
The owner presses "Trust" at every `mise run run`: play starts its server on a random loopback port (`tools/harness/src/run/play.rs`, `listen: "127.0.0.1:0"`) and the client pins a key per address (`core/src/net/trust.rs` `Pins`), so each run is a new address. A player's own server, started by their own client or harness, should be trusted without asking; single-player runs the server as a child on loopback (D-B55FU43Y54ZJ5EEM).

### Done-when
- `mise run run` never asks to trust the server its harness started
- A server the player did not start still asks, and a changed key at a pinned address is still refused

### Notes
- The owner works on it from the agent2 session (2026-12-17); plan on the shelf, handoff/2026-12-17-agent2-plan.md
- Design review (2026-12-17, Opus, read-only): the vouch over a fixed loopback port (a fixed port still asks once per
  player folder, clashes with other servers and does not carry over to single-player); the fixes are folded in above,
  the owner ruling on the criterion, the decision's amendment and play's refusal.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Finding 3 of review 67 is fixed; left is the owner's `mise run run` (the first criterion), then finalize.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Code in 5325dc3d. Full gate on it (`mise run check && mise run analysis && timeout 10m mise run test`): green;
  check 14 s, analysis 8 s, suite 124 s of its 151 s budget (unmeasured run).
- Core `a_vouched_key_joins_unasked_and_unpinned_unless_another_is_pinned` (`core/src/net/client.rs`): a vouched key
  joins with no `Event::Trust` and writes no pin; with another key then pinned, the same key is `Verdict::Changed`.
- `an_unusable_player_folder_is_an_error_at_init` (`capi/tests/c_api.rs`): a `trust_key` that is empty, words or
  uppercase is `BadArgument`; the key's text form starts the core.
- `client_test` step 8 passes `--trust-key` with the changed key and still expects the refusal (client asan run in the
  gate: "changed key refused").
- `play_keeps_its_world_its_player_and_the_persons_display` (`tools/harness/src/run/play.rs`) checks the client's args.
- Review 67 finding 3: `a_vouched_key_joins_unasked_and_unpinned_unless_another_is_pinned` goes on through Forget and a
  retry, which joins with no `Event::Trust` and writes no pin; unvouched,
  `a_server_is_trusted_refused_and_told_apart_through_the_c_api` (`capi/tests/c_api.rs`) asks to trust again after
  `mork_core_forget_server`.
- - Criterion 1, on 2026-12-21 at d6086c04: the real `mise run run` on a virtual display with a fresh player folder. The harness's server was on a new loopback port (44661), no click was given, and the client joined 38 ms after connecting and was playable after 28.2 s (software rendering). Its log holds no trust question, and the player folder holds no pin. A join that waits on the question never reaches playable. Criterion 2 is the tests above and window_ui's trust phases

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-PGXHPDFUMPM7NPDX refs gain `core/src/net/client.rs#join` (the vouched judgement), `core/src/net/client.rs#Link`, `capi/src/state.rs#MorkConfig` (`trust_key`), `tools/harness/src/run/play.rs#client_args`
- perf: no performance surface: one key comparison on a join's trust judgement, and a parse at init; no per-frame or per-tick path touched.

## Log
- 2026-12-17 initialized
- 2026-12-17 phase initialize → execute
- 2026-12-17 design reviewed; owner's rulings on the criterion, the decision's amendment and play's refusal folded into scope
