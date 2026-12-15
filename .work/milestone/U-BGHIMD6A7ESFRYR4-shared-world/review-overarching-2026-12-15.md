# Overarching review 56 (2026-12-15), range a45f0812..91df1eee

Scope: 18 first-parent commits on `main` (`a45f0812..91df1eee`), 97 files (+2,521/-1,129). Three counted merges: **frame-build-settled** (`7d95b930`, closed `34b685d3`; slice predict-build closed `b3eb1b3e`): client `--settle` (`client/src/settle.{c,h}`), `Predictor::live()`, `MorkPrediction.live`, `WalkReport::clear`, `Schedule::clear_clipped`, `mork_core_prediction_counts_clear`, frame-build reading its builds over the settled leg. **harness-process S7a, harness-frame-checks** (`bddb7f11`, closed `65cc588d`): the stamped-run gate `tools/harness/src/run/gate.rs`, the 19 check and evidence runs in `tools/harness/src/run/frame_run.rs` as `How::Frames` with `bundle-run.sh` and `ci.yml` dispatch, five scripts deleted, the flaky `process.rs` test fixed with a FIFO, `Supervisor` integration tests. **power-rule** (`3d35a783`, closed `91df1eee`): `verdict.rs` `Measurement::{Unlocked, Suite, Reference}`, a locked reference measurement void unless started at performance on AC; D-V5L3RY3OGNJDL3DT, L-AHDU7P6UGMQZ33RI; the pinned anchor `20261214T205359Z-scenarios`; B-YNZYLNEX3UIGZ6V3. Also in range: review 55's fixes (`e4e07866`) and records-only start/close commits. Code judged at `91df1eee` (HEAD `b69db61d` adds records only). `dev-proc check`: `ok (1 root)`. Cornerstones: D-PSG42SGCEEZ762OS holds (the new C API call and the `--settle` path allocate nothing); D-EXHBTKQYWWCHTYMC holds (`mork_core_prediction_counts_clear` via cbindgen with `MORK_NODISCARD`); D-276Z5EFVMZJ73CIW holds (`Predictor::live()` is client-side prediction state, no wall clock); D-B55FU43Y54ZJ5EEM, D-3POLEMZNRYHNLS6C, D-KLDRXVXUNT5YLWRL untouched. No files edited, created or deleted; nothing built, run or measured. No suite-times file was supplied for this review.

**Findings: 0 Must, 3 Should, 1 Nit.**

## Findings

### 1. Should — cadence lines, S7a evidence and two new backlog items are incomplete (review 55 finding 2 recurs)

**Check:** 1, 2, 4.

**Evidence:**
- `project/mork/STATE.md` cadence lines in range: `:548` "predict-build frame-build-settled merged (7d95b930); … merge 1 of 3 since review 55 at a45f0812" names no CI run, though it is a code merge (the cadence bullet makes it an incomplete line); `:552` "U-C7YDXUMXCB4BWPKD merged, CI 49378250809; merge 2 of 3" names the unit by id, not by name (harness-frame-checks); `:553` "power-rule merged (branch CI 49390395736)" names the branch run, not main's CI of the merge.
- `slice/harness-process/STATE.md` at `91df1eee`: `## Evidence` holds S1–S6 and no S7a entry. The facts the task STATE held before `65cc588d` deleted it are gone: merge `bddb7f11`, CI `49378250809` (branch `49374905565`), the unmeasured suite 96 s of 151, check 10 s, analysis 15 s, the local software-rendered doll-grounded, sky-day, glow, coarse-look-48 and darkened-actors runs, 1,258 Rust tests. The slice's `## Log` has a doubled date ("2026-12-14 2026-12-14 S7a …"). PLAN.md's S7 note says S7a "is done" with no merge or close hash, unlike S4/S5's "Merged as … (closed …)".
- Slice criterion 2 asks each moved run to "run as a harness subcommand from a checkout and from a bundle". `scripts/bundle-run.sh:66-74` now dispatches the 19 to `harness run <name>`, but the S7a evidence shows only checkout runs; no bundle or deploy run of any of the 19 is recorded.
- `backlog/B-VR2RH7FYQZKDBDNW` (made by `e4e07866`) is malformed: its title line ends "…reads every line kind it knows strictly ## Why" (the heading was folded into the title), and the template's `## Why` ("TODO: …"), `## Done-when` (empty comment) and `## Notes` ("TODO") follow after the real Notes. It has no observable done-when. `backlog/B-YNZYLNEX3UIGZ6V3` has only the template comment under `## Done-when`.

**Wrong side:** the records; the code and CI are as described.

**Fix (lead, records):** at `:548` add main's CI of `7d95b930`; at `:552` name harness-frame-checks and `bddb7f11`; at `:553` name main's CI covering `3d35a783` or say why branch CI stands. Add an S7a entry to the slice's `## Evidence` (merge, close, CI, suite facts above), fix the doubled date, give S7a's hashes in PLAN.md. Run one of the 19 from a deployed bundle and record it under S7a, or state that criterion 2's bundle half is open for S7a. Rewrite B-VR2RH7FYQZKDBDNW as one title, one `## Why`, a `## Done-when` ("every known line kind parses strictly or fails the read; `builds_report_line_matches_frames_judge` is renamed") and one `## Notes`. Give B-YNZYLNEX3UIGZ6V3 a done-when, e.g. "two more scenarios runs on the reference machine at performance show frame-unsynced.system.max under 95 % of budget, or a cause is named; the same for frame-players worker-latency p99".

### 2. Should — the client's new `settling …`, `refetches:` and `settled:` report lines are outside the reader, `report.h`'s format list and PILLARS Agreements

**Check:** 3, 4.

**Evidence:** frame-build-settled added client report kinds: `client/src/window_main.c` prints `settling walk moving:` / `settling walk stationary:` (via `report_walk_prefixed`), `settling refetches: chunks N, columns N, digests differing N`, and `refetches: …` at cleanup; `client/src/visit.c` prints `settled: at server tick N, M ticks heard`; the client adds `mark connect-to-settled`. The task's criterion 4 and its measured result are read off these, as are frame-build's gates in `scripts/frame-players.sh`. `git grep "refetches\|settl"` in `client/src/report.h`, `tools/harness/src/report.rs` and `PILLARS.md` at `91df1eee` finds nothing (beyond an unrelated `check: viewpoint … never settled` fixture). `report.h`'s header lists the line kinds "the harness report reader parses", and PILLARS `:82` names `ClientReport::read` as that agreement's check, so these lines are produced and consumed with nothing holding the two sides together. S7b moves frame-build onto the harness and this reader, which is where the gap bites next.

**Wrong side:** the agreement records and the reader's coverage; the lines are sound.

**Fix (backlog, fold into B-VR2RH7FYQZKDBDNW):** add to its Why: "the `--settle` lines (`settling walk …`, `settling refetches:`, `refetches:`, `settled:`) from frame-build-settled are read by frame-players.sh and the measured judgement, yet are not in `report.h`'s list, `ClientReport::read` or PILLARS `:82`"; add to Done-when: "the settle lines parse strictly in `ClientReport::read` and are listed in `report.h`".

### 3. Should — `frame_run.rs#map_darkened` is a second, raw-string parser of `check: viewpoint` lines

**Check:** 3.

**Evidence:** `tools/harness/src/run/frame_run.rs#map_darkened` decides that a darkened run failed only by darkening with `line.contains(": fails, ")` and `line.ends_with(": fails, a pixel drawn darker than the sim")`, a copy of the failure text in `client/src/window_main.c:805`/`:871`. It reads the raw line because `ClientReport::read` drops the `: fails, …` tail (review 55 finding 1, held by B-VR2RH7FYQZKDBDNW). The test `darkened_mapping_accepts_only_clean_darker_pixel_failures` pins the harness side only; nothing ties it to the client's string.

**Wrong side:** the code (the harness's reader); B-VR2RH7FYQZKDBDNW does not name this site.

**Fix (backlog, in B-VR2RH7FYQZKDBDNW):** add to its Notes and Done-when that `ClientReport::read` keeps the `check: viewpoint` failure reason as a typed value and `map_darkened` matches on it instead of raw lines.

### 4. Nit — "settle" names three things

**Check:** 3.

**Evidence:** `gate.rs`: `Steps.settle` and `run_steps`'s "settle" step (the refusals before the stamp; test `gate_settle_refusal_creates_no_run_dir_…`). `frame_run.rs`: `struct Settled`, `settle_frame_run`, and the guard derivation's "check settle frames" (D-XDQ52J3CWCCNGQVL: the replica has settled). The client: `--settle`, `settle_view_settled`, `visit.settled` (view meshed, replay live). S7b brings frame-build, which runs with `--settle`, into `frame_run.rs`, where all three meet.

**Wrong side:** the code.

**Fix (lead, at S7b, or noted in S7b's design):** rename the gate step (e.g. `preflight` or `refuse`) so "settle" stays with the view and the replica.

## Check 5: the suite against the rule

`server/tests/servers.txt` gained no entries (51). New tests in range: unit tests (core `predict::tests::live_agrees_with_record`; capi `state::tests::mid_walk_clear_keeps_moving_phase_and_zeroes_clipped`, seen to fail and mutation-proven against `moving`, `moving_from_tick`, `told_tick`; client `settle_checks` in `settle_test.c`; harness `gate.rs` ×9 and `frame_run.rs` ×5; `verdict.rs` `only_a_locked_measurement_on_the_reference_machine_requires_performance_and_reported_ac`); integration without a real server (`capi/tests/c_api.rs#prediction_counts_clear_checks_handle_and_zeroes_counts` on `StubServer`; `tools/harness/tests/supervise.rs`'s three tests on stand-in processes, no Xvfb, no sleeps); one wall-clock test (`server.rs#player_playing_tracks_whether_a_joined_seat_is_still_running`, wall guards and pace, carries `// wall:` markers, runs a stand-in script); the `process.rs` flaky fix replaces a timing race with a FIFO. Each is fail-first or mutation-proven as its unit's evidence records; none adds a server to the world group. Suite times at merge (unmeasured): frame-build-settled 92 s, S7a 96 s, power-rule 88 s of 151; check 6–10 s, analysis 10–15 s of 60. S7a adds Rust tests only and no shell step, so no counted suite measurement was owed; the 96 s is the largest unmeasured figure since review 54, so the lead should run `scripts/suite-times.sh` and save it beside this report. No suite-times input was supplied, so the per-target ledger is unchecked here.

## Raised importance

None. The range's decisions, D-V5L3RY3OGNJDL3DT (amended) and predict-build's four (D-6UTZ2BJ7UOSJJHUM, D-FJ7Q2TFMHGGSNBPI, D-LDJ3B6AJMREL5QJO, D-M5ZVI4V3XBW5LUDL), are already structural; no lower-importance decision is now carried by new code. No cornerstone move is proposed.

## For the owner

1. **frame-unsynced.system.max is at 2971 of 3000 µs (99 %) on the performance anchor (B-YNZYLNEX3UIGZ6V3).** (a, recommended) Keep the budget and watch the next two scenarios runs on finding 1's done-when; (b) investigate the 2.9 ms terrain-cull spike now; (c) raise the budget.
2. **frame-eyes, frame-walk and the beam runs still read whole visits that include the join (B-O5JWFV5NJAD2Z6LT).** Moving them onto `--settle` shifts their scenarios baselines. (a, recommended) Accept the baseline move as one step, with a fresh anchor after; (b) keep whole-visit readings; (c) wait for an edit-tolerant window (B-DA4DK4U6PXFMSSZW).
3. **frame-build-settled: does building during the join have to feel the same as building once settled?** The settled run left 1 of 49 builds unjudged and showed no stalls; the join-time gap is B-YINKYJDCGP5NEBNM. (a, recommended) No: judge at rtt-100 in play, pull B-YINKYJDCGP5NEBNM only if play shows it; (b) yes, pull it now.
4. **Still open from review 55:** rejoin-seat, `mork-scenarios.timer` enablement for test-shape, and the play judgements (avatar feel, zombie hunt, devtools panel, flight, keys). The power-rule question is settled (performance on AC, anchor pinned).
