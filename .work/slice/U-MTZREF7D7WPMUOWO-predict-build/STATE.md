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
Design passed its final check (ready to code task 1); merge the design, then PLAN task 1's server and wire commits on their own branch. Owner questions, none blocking tasks 1–3:
- `predicted-sky` (ask after the owner has played task 2's drawn build): until a predicted edit lands, sky light follows the server's column tops, so a predicted roof leaves the whole column below it sky-lit, and a predicted break opens the column down to the next solid block lit by flood (14) rather than by the sky (15), for a round trip. Should the client predict column tops so both show at once? Recommend: no, keep the round trip. D-DN5S2O3ILYK6OQWP makes the authority the tops' one writer, the difference is one light level or a roof's shade for a round trip, and placed lights already show at once.
- `denial-cue` (non-blocking for tasks 1–3): should a build the server denies after it was shown carry a cue of its own (sound or mark), or is the block snapping back with the strike cut enough? Recommend: snapping back is enough for this slice; a cue is UI work that the counts can justify later if denials prove common in play.
- `prediction-latency` (predict-walk STATE) gates acceptance here too; unchanged, no new question.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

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

## Log
- 2026-12-13 initialized
- 2026-12-13 design and plan written
- 2026-12-13 design revised after review: cover and missed rule, fixed R with spans, tracer through the walk with one drawn slot, occupancy and unready rules, task order around predict-walk task 2
- 2026-12-13 re-review fixes: entries leave with their chunk, contested phase asserted from the server, drawn invariants instead of a race, outcome ring cleared on reset, span premise, pending-entry outcomes, crowded inputs, `predicted_slots` floor
- 2026-12-13 final check fixes: C derived from content reach and chunk edge, timing-free drawn invariants, two-slot gaps written down; ready to code task 1
- 2026-12-13 phase initialize → execute
