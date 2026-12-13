---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-13
success_criteria:
  - Scenario tests cover acknowledge, deny and roll back of a predicted break and place
  - Two players building under impairment stay in sync
  - The owner judges building feel in play
---

# slice/predict-build

## Purpose
Break and place as predicted actions that the server acknowledges or denies (reach, occupancy, unloaded chunk, out of the eye's sight, D-6YBFH3WEBI7SLHEA), with rollback: milestone PLAN slice 9, after predict-walk's tracer.

## Scope
In: the own player's break and place predicted with the server's judge, drawn at once and rolled back on the server's outcome; per-build outcomes on the wire; predicted edits in the walk's replay collision; aim from the judged pose; counts and impaired measurement.
Out: other players' or mobs' builds predicted; predicted column tops (sky light) unless the owner asks; a denial cue beyond the rollback and cut strike; changes to the server's judgement or its rules (D-6YBFH3WEBI7SLHEA).

## Context & constraints
Predict-walk task 1 is on main (replay ring, rebase, fence, `ReplicaTerrain`, `Replica::collision`); its task 2 is in flight (its branch adds `Sim::place` and changes `enqueue`), so task 1 here lands its server and wire commits first and its predictor and client commits after that merge. The Actors datagram is full (L-LV4XWVD3MPHJB3NI); outcomes travel in a datagram of their own. Cornerstones D-276Z5EFVMZJ73CIW, D-PSG42SGCEEZ762OS, D-B55FU43Y54ZJ5EEM, D-EXHBTKQYWWCHTYMC and D-KLDRXVXUNT5YLWRL hold, and so does the decision D-GYSU6IRHWRKW2AAF (one sky clock). DESIGN.md settles the boundaries; PLAN.md orders tracer, playable, hardening, measure and play.

## Next
Task 1 sub-step 1 (*Server and wire*) and its review fixes are merged on main: `Builds` datagram (tag 24, `BUILD_OUTCOME_REPEATS = 4`, `BUILD_OUTCOME_RING = 8`, ceiling `MAX_BUILD_OUTCOMES = 127`, explicit outcome codes in `protocol.rs` refusing `seq == 0` and `Landed` with `version == 0`, source-derived `PROTOCOL_DIGEST`), client datagram validation ignoring unknown seqs and refusing malformed headers and entries, per-seat outcome ring in `Pilot` (documented in module header, surviving `Pilot::restart`/`Pilot::relocate`, cleared by `Pilot::reset`, spans on `Pilot::stall` and receipt refusal), `Sim::build` outcomes and `Builds` queued before `Actors` in `Sim::tell`, and `MIN_OUTBOX` raised to 7 (five tick datagrams plus a height-changing edit's `Edit` and `ColumnEdit`) with outbox floor test. Local `mise run check` (29 s), `mise run test` (110 s, 1073 Rust tests), and `dev-proc check` pass. Next: wait for `predict-walk` task 2 to merge to main, then implement task 1 sub-steps 2–4 (predictor, client matching, thin drawn path). Owner questions, none blocking tasks 1–3:
- `predicted-sky` (ask after the owner has played task 2's drawn build): until a predicted edit lands, sky light follows the server's column tops, so a predicted roof leaves the whole column below it sky-lit, and a predicted break opens the column down to the next solid block lit by flood (14) rather than by the sky (15), for a round trip. Should the client predict column tops so both show at once? Recommend: no, keep the round trip. D-DN5S2O3ILYK6OQWP makes the authority the tops' one writer, the difference is one light level or a roof's shade for a round trip, and placed lights already show at once.
- `denial-cue` (non-blocking for tasks 1–3): should a build the server denies after it was shown carry a cue of its own (sound or mark), or is the block snapping back with the strike cut enough? Recommend: snapping back is enough for this slice; a cue is UI work that the counts can justify later if denials prove common in play.
- `prediction-latency` is answered: the owner plays at a 100 ms round trip (50 ms and 20 permille each way), so acceptance is measured at rtt-100 only.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Task 1 sub-step 1 (*Server and wire*, branch `task/predict-build`, including review fixes):
  - `core/src/protocol.rs`: `Builds` (tag 24), explicit outcome codes, `BUILD_OUTCOME_REPEATS = 4`, `BUILD_OUTCOME_RING = 8`, compile-time ceiling `BUILD_OUTCOME_RING <= MAX_BUILD_OUTCOMES = 127`, `Landed` refuses `version == 0`, full-datagram and malformed-count/entry pins (`builds_read_in_place_pin_their_layout_and_refuse_what_is_malformed`, `every_datagram_message_at_its_fullest_fits_a_datagram`), FNV-1a sample pin `2_144_861_785_256_376_170` on main with zombie's chase flag (`PROTOCOL_DIGEST` tracks source).
  - `core/src/net/client.rs`: `Tag::Builds` validated in-place and ignored cleanly; header-count and length-valid malformed-entry (`seq == 0`) refusal tested (`builds_datagram_decodes_cleanly_ignoring_unknown_seqs_and_refuses_malformed`).
  - `server/src/pilot.rs`: fixed per-seat `OutcomeRing` (zero heap allocations, `block::tests` exact; documented in module header), repeats for `R` ticks and evicts oldest on overflow, `Pilot::stall` collapses due builds into one `Dropped` span, `Pilot::receive` collapses contiguous refused builds into one `Refused` span per tick and splits around accepted inputs, ring survives `Pilot::restart`/`Pilot::relocate` and clears on `Pilot::reset`.
  - `server/src/sim.rs`: `Sim::build` returns `BuildOutcome` (`Landed`, `Denied`, `Unstored`), `Sim::tell` queues `Builds` before `Actors` only while active outcomes exist (`build_outcomes_travel_before_actors_for_landed_denied_and_unstored_and_repeat_for_r_ticks`, `stalled_and_refused_builds_reach_the_outbox_as_spans_before_actors`, `a_tick_with_every_datagram_and_a_height_changing_edit_drops_nothing_at_min_outbox`).
  - `core/src/content/server.rs` & `server/tests/world.rs`: `MIN_OUTBOX` raised to 7 counting `Builds`, `ColumnDigests`, and a height-changing edit's `Edit` + `ColumnEdit`; `the_servers_capacities_are_checked` and `a_full_outbox_drops_datagrams_and_the_digests_make_the_client_whole` pass.
  - Checks: `mise run check` 29 s (budget 60 s), `mise run test` 110 s (budget 151 s, 1073 Rust tests + C/ASan suites, no new server starts), `dev-proc check` clean.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: Why a build is predicted and judged from `told_position` of the pre-step replay state with the server's own `build::judge`, and a reach or sight denial from a differing pose is a walk misprediction that rolls back, not a server tolerance (DESIGN 1).
- [ ] decision: Why predicted edits live in a predictor table laid over replay collision, re-judged each replay while pending, never in the replica (DESIGN 2).
- [ ] decision: Why build outcomes travel in their own per-client `Builds` datagram repeated for a fixed `BUILD_OUTCOME_REPEATS` ticks, with dropped and refused builds as spans, not in the full Actors header, the control stream, an acknowledged stream or a Welcome-carried R (DESIGN 3, ceiling 127).
- [ ] decision: amend D-XBNNKJR7UBBUIRZK: the own strike follows the first judgement and is cut at send on a predicted denial; the `denial-cue` answer closes its open consequence.
- [ ] decision: Why a chunk with predictions draws from a shown slot built by a worker, and the light check treats such frames as unsettled (DESIGN, Drawn terrain).
- [x] backlog: close B-HDOSFV24TISTWNTZ on main when task 1 sub-step 1 merges (`MIN_OUTBOX` raised to 7 covering `Builds`, `ColumnDigests`, and a height-changing edit's `Edit` + `ColumnEdit`, and `Sim::tell` doc updated).
- [ ] perf: sub-step 1 keeps the per-seat outcome ring inline in `Pilot` (zero heap allocations, verified by `block::tests`), sends no `Builds` datagram when idle and at most 74 bytes/tick (8 entries) when active; reference-machine `scenario-world` tick and bandwidth measurement waits for task 1's merge.

## Log
- 2026-12-13 initialized
- 2026-12-13 design and plan written
- 2026-12-13 design revised after review: cover and missed rule, fixed R with spans, tracer through the walk with one drawn slot, occupancy and unready rules, task order around predict-walk task 2
- 2026-12-13 re-review fixes: entries leave with their chunk, contested phase asserted from the server, drawn invariants instead of a race, outcome ring cleared on reset, span premise, pending-entry outcomes, crowded inputs, `predicted_slots` floor
- 2026-12-13 final check fixes: C derived from content reach and chunk edge, timing-free drawn invariants, two-slot gaps written down; ready to code task 1
- 2026-12-13 phase initialize → execute
- 2026-12-13 task 1 sub-step 1 (server and wire) implemented and verified locally
- 2026-12-13 task 1 sub-step 1 review fixes applied (`MIN_OUTBOX` 7 + outbox floor test, `Landed` version 0 refused, client malformed-entry check, `pilot.rs` module doc)
- 2026-12-13 task 1 sub-step 1 merged on main; wire pin re-taken with zombie's chase flag; B-HDOSFV24TISTWNTZ closed
- 2026-12-14 PLAN and DESIGN name rtt-100 alone and the renamed impaired walk test, as predict-walk dropped each-way-100
