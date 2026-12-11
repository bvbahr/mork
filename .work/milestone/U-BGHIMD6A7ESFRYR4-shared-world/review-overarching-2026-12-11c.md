# Overarching review 37 (2026-12-11), range 6fba6059..cd11ae18

Scope: fix/review-36, the owner's review-36 answers, task/suite-stamp, task/avatar-measure, task/shot-out, task/check, task/poll-subtree, task/cave-fog, the merged parts of task/terrain-spike, task/first-frame, task/join-split and task/beam, the opening of task/view-unwhole and task/bundle-cost, and the records around them. The review ran through pi (anthropic/claude-fable-5-2), read-only: nothing built, run or measured by it; the range's log and diffs were given to it as files. Read in full: the log, both diffs, the suite-times file beside this report, PILLARS.md, AGENTS.md, all six cornerstones, review 36's report, the four pending-rank decisions and the project Log from 2026-12-10 on. The lead checked each finding against the files before acting on it, and dropped one (Holding, "The pulls").

**Findings: 0 Must, 4 Should, 5 Nit.**

## Findings

### 1. Should — This review has no measured suite run
- **Check:** 4 and 5; PILLARS "The cycle stays lean"; D-4DCUEZRCVRYPM5K4.
- **Evidence:**
  - PILLARS, "The cycle stays lean": the whole suite is judged "on a quiet measuring host … at each overarching review and each milestone measure". D-4DCU's Decision, first bullet, and `mise.toml`'s comment on `TEST_BUDGET_SECONDS` say the same.
  - This review's run is the build host's, unmeasured: 85 s, which test.sh prints as "of its 151 s budget".
  - The last counted run on record is suite-stamp's at 3def85ec (131 s; project `STATE.md:358`). The ten unit merges of finding 2 and all 11 added tests came after it.
  - D-P3OJF4OCK3VFPXCE and D-RU5OXNOXJ2EKDEIZ: suite times from different hosts are not compared, so 85 s on the build host says nothing about the 151 s.
- **Wrong side:** the practice. The rule and its command (`mise run suite-measure [commit]`) agree; the run was not taken.
- **Disposition:** backlog B-3YKHKVQWC6WHS7YB: the lead runs `mise run suite-measure` at this range's tip or later and logs it.

### 2. Should — Ten unit merges passed with no merge count logged, and the review came late
- **Check:** 4; AGENTS.md Drive, cadence and integrate.
- **Evidence:**
  - Project `STATE.md:354-373` holds no "merge n of 3 since the review at" line. The last is `:353` (step 6, "3 of 3 since the review at a18a0709").
  - The unit merges since review 36: suite-stamp (3787f1ec), avatar-measure (1808afd9), shot-out (ac3ca7d2), check (3c18710f), poll-subtree (6d1583a9), terrain-spike's split (c8d1d615), cave-fog (344e31ed), first-frame (202167f9), join-split (c5ef33db), beam (7cc0d564). By the cadence this review was due after the third.
  - CI run ids are on record for check (night `STATE.md:45`), first-frame and join-split (project `STATE.md:371-372`) only; night `STATE.md:46` says of cave-fog "CI waived for main's run on the merge push", with no run named after it.
  - Review 36, finding 3, was the run-id half of this gap, a third time; B-PVB2PFGYLB4736JK was filed for it and is not done.
- **Wrong side:** the practice. Nothing recorded says the rule no longer fits.
- **Disposition:** fixed directly: B-PVB2 noted that the line's form should carry both the count and the run id (1cc9f702); the project Log's review-37 line restarts the count at this review.

### 3. Should — B-3KNEWSGNVUHM32VD was done and still in the backlog
- **Check:** 2.
- **Evidence:** the item still said "Only a CPU test stands in today"; task/check was opened from it (1a6fef18) and closed (a869314b); night `PLAN.md:151` says "B-3KNEWSGNVUHM32VD closes"; D-DN5S2O3ILYK6OQWP's Consequences describe the GPU check and D-YFHP4XFISQ2KNXGW records it.
- **Wrong side:** the backlog.
- **Disposition:** fixed directly: the item dropped (1cc9f702); night `DESIGN.md:408` and `PLAN.md:140` cite D-YFHP4XFISQ2KNXGW (4159cd5c).

### 4. Should — terrain-spike's cull finding was about to be filed beside B-CTMK, whose figures it replaces
- **Check:** 2.
- **Evidence:**
  - B-CTMK6BEQ2XTF4SEV (2026-12-04): cull by chunk, "cuts the tests by that factor" (2.7 pages a chunk), with a note to re-measure first.
  - terrain-spike `STATE.md` Evidence: the cull is the spike (3,075 of 3,133 µs), `list_seen` walking up to 22,115 live pages in 12,256 chunks.
  - Its Harvest had "backlog (perf): a cheaper terrain cull … test chunks, or blocks of chunks, rather than pages" and named no existing item.
- **Wrong side:** the backlog item's figures are stale; the Harvest line was a duplicate in waiting.
- **Disposition:** fixed directly: a note on B-CTMK with terrain-spike's re-measure, and the Harvest line says it goes into B-CTMK (1cc9f702).

### 5. Nit — "standing run" meant two things, and "check" names two
- **Check:** 3; D-WBK5FRXWG7ZVCJJW.
- **Evidence:**
  - "The standing frame run" is frame.sh's measured run (D-CBCY `:33`, night `PLAN.md:89`, `:118`, B-XOSUYHHCYGKILRNI).
  - D-YFHP's title, Context, Why and Consequences, D-DN5S `:36`, B-SNPNB7R6DVM4DI5W, night `DESIGN.md:417-419` and `client/src/light_check.h:16-19` used "standing run" for any run that does not check, play included; `light_check.h:41` already said it plainly: "A run that does not check".
  - D-WBK5 gives "check" to the pump's unit of work (`MorkPumpLimits`, `core/src/content/client.rs:343-348`). The range adds the light check's `check_pixels` and `check_light_exponent` to the same `MorkConfig` that carries `pump` (`capi/src/state.rs:118-134`). D-WBK5 is silent on that second sense.
- **Wrong side:** the new records and comment, for "standing run". For "check", D-WBK5 is short a line, or one of the two senses a word.
- **Disposition:** fixed directly: "a run that does not check" in each (4d184bb6); a note on B-BCBM5NPZW5TPH7GH for "check" (4d184bb6).

### 6. Nit — Three code comments and a design still cited backlog ids that review 36 repointed in the records
- **Check:** 4; review 36, finding 5.
- **Evidence:** `tools/harness/src/scenarios/store.rs:773` cited B-6CKU3HWAWI3IKXAE, dropped; `server/tests/world.rs:1113`, `server/tests/support/mod.rs:1195` and limits `DESIGN.md:97` cited B-LCRKFUSRH743OFQ5, which became slice/test-shape.
- **Wrong side:** the comments.
- **Disposition:** fixed directly: D-XZPKTZAKR3B25SHE in each (9d1e6bf6).

### 7. Nit — The check's new code cites "slice/night DESIGN part 5", a document deleted at the slice's close
- **Check:** 4; PILLARS Zero drift.
- **Evidence:** `capi/src/ffi.rs:1432`, `capi/src/state.rs:1190`, `core/src/replica.rs:689`, `core/src/replica/check.rs:1`, `client/src/light_check.h:9`, `scripts/darkened.sh:2`. The decisions that outlast the slice exist: D-YFHP4XFISQ2KNXGW and D-XDQ52J3CWCCNGQVL. The pattern is older than the range (36 "DESIGN part" cites in code and scripts).
- **Wrong side:** the comments, harmless until the slice closes.
- **Disposition:** fixed directly: a `process:` Harvest line on slice/night, so at its close each cite goes to the decision that carries the part (4d184bb6).

### 8. Nit — Two new backlog items named the build host and its paths
- **Check:** 4; AGENTS.md Drive (hosts are named only in the untracked `CLAUDE.local.md`).
- **Evidence:** B-DK4TGFGXNF4FHYD2 `:8` and B-EMEVXT7YPIUHKKVM `:8` named the host; both gave its absolute log paths.
- **Wrong side:** the items.
- **Disposition:** fixed directly: "the build host" and the log's name in its build folder (1cc9f702).

### 9. Nit — L-VCVFIH5LDN32DY64 kept the superseded poll beside its replacement
- **Check:** 2; PILLARS Zero drift ("replace superseded text").
- **Evidence:** `:18` said in the present tense "The driver's memory poll is one pass over /proc … about 3 % of one thread", then appended "Since task/poll-subtree the pass reads only the supervisor's subtree".
- **Wrong side:** the learning.
- **Disposition:** fixed directly: the subtree's figures as the present, the full scan's as what it replaced (837a9fc6).

## Ranks
Applied by this review (D-DIFJIZBEBYFBX2NZ), in 08f43ae3:
- **D-WBK5FRXWG7ZVCJJW: structural.** Its words are the names of C API results, protocol types, content keys, counters and player text across core, capi, server, client and content (about forty refs). D-WKXBE4UQWRSC7MZS (structural), night's DESIGN and criteria, B-BCBM and B-AIOM rest on it. Overturning a call is a rename across every unit.
- **D-GFA2WEPZTFD5MWA7: structural.** It decides which facts the C API owns: the timing lines, the player's folder, the clocks' labels. `capi/src/ffi.rs`, `core/src/folders.rs` and `client/src/report.c` cite it; D-NBON and perf-hud's DESIGN lean on it; it fixes how D-EXHBTKQYWWCHTYMC's "the C client owns platform" is read. One subsystem's shape.
- **D-NBONQOCRU2UWE2FN: structural.** D-CBCY (structural) says "D-CBCY4M2MH23FPM7A's instruments are these"; D-5Z5Q, D-RU5O and D-GFA2 cite it; its gates and clocks are in `scripts/frames.sh`, `scripts/env.sh`, `tools/harness/src/verdict.rs`, `capi/src/timings.rs`, `server/src/generation.rs` and the client. Every measured unit in this range ran under it.
- **D-6APLHSJFZUOZ2F3A: stays local.** One mechanism (`assets_unpack`, `assets_needed`, `placing`) with its callers in scripts and mise tasks; no decision or pillar cites it. Overturning it is an edit to `env.sh` and those callers, not rework across units.
- **Also raised: D-N7G7P7MV55V2NHX2.** AGENTS.md's "Performance is accounted for in every unit" is its rule; D-CBCY and D-XZPK (both structural) cite it; every unit's Harvest carries its line.
- **Also raised: D-3HPAQES75JLJC2T7.** D-WAITJHUJJGGWCIPM (structural) takes "the C API is the public contract for replacement clients" from it; D-GFA2, D-MCHY, avatar `DESIGN.md` and perf-hud `DESIGN.md` lean on it.
- D-RU5O and D-P3OJ are not proposed: the owner kept them local on review 36's sheet.

## Check 5: the suite against the rule
- **Times** (`review-overarching-2026-12-11c-suite-times.md`, unmeasured, loaded build host; see finding 1):
  - 824 tests against 824; 204.3 test-seconds against main's median 219.0 (−14.7). Main's newest CI run already holds the range, so it shows no test added; against review 36's file the count went 813 to 824.
  - crowd 21.5 s of its 42.0 target; viewer 9.4 s of 19.8.
- **Review 36's two to watch:** the two lossy-link tests read 7.9 and 7.7 s against main's CI median of 5.6, as they read 8.0 and 8.3 against 5.8 and 5.7 last time. CI's median did not rise, so the gap is the build host against CI's runner, not growth. Closed.
- **Tests added (11), none in the slowest list, all item 1's path:**
  - `capi/tests/c_api.rs`: `the_check_takes_a_pictures_pixels_through_the_c_api_within_its_bounds` and `the_footprint_counts_the_checks_storage_in_the_process_block`; the first uses the file's existing stub listener, not a mork server.
  - `core/src/replica.rs`: `a_settled_frame_is_judged_against_the_sims_light_found_afresh`, `an_edit_or_a_carriers_step_after_drawing_leaves_the_frame_unsettled`, `the_check_refuses_what_is_no_pixel_of_a_picture`.
  - `core/src/replica/check.rs`: `a_side_on_a_chunks_face_is_judged_in_the_chunk_in_front_of_it`.
  - `test-support/src/wall.rs`: `a_span_in_laps_is_the_sum_of_its_steps_each_named_under_it`.
  - `tools/harness/src/trial/rung.rs`: the four `Find` tests, which start `sh` and `sleep` children and no server.
  - None asserts wall time; the one new sleep is `support/world.rs`'s `// wall: pace`.
- **One to know:** `this_kernel_keeps_the_children_lists` fails the suite on a host whose kernel lacks `CONFIG_PROC_CHILDREN`. That is by its own comment and is no speed assertion, but it is a host fact the suite now requires.
- **Behaviour that needed a server extended what exists:** the join's steps are laps of the shared `viewer` and `scenario::world` (`support/world.rs#open`); the eight players' frames are parts of the measured scenarios (`scripts/scenarios.sh`); the first frame is a budget on an existing part (`trials.json`).
- **Ledger:** `server/tests/servers.txt` gained no entry since 6fba6059. The range's changes under `server/tests` are in `support/mod.rs`, `support/world.rs` and one `.wall()` in `world.rs`, with no new test function; `tools/harness/tests` is untouched.

## Still open from earlier reviews
- **Review 35, finding 5:** no anchor pinned and no timer; AGENTS.md's "runs main daily" is still ahead of the practice. It now waits on join-split, terrain-spike and first-frame, all awaiting the owner; join-split's Evidence adds that the store holds no main-line run.
- **Review 35, finding 4, in part:** `trials.json` still cites D-RST3TMLDWCF77PJZ for `world.edit_drawn`'s 4 frames, which that decision gives as an example.
- **Review 35, finding 7:** `build.sh`, `env.sh` and D-OYBW are fixed in range; "the measured scenarios" in the other files stays on B-BCBM.
- **Review 33, finding 7:** B-THWLVU7EGBVZKMYO; D-CBCY still names the machine.
- **Review 36, finding 3:** see finding 2.
- **Review 36, finding 4:** B-TTSV and B-OR5T carry their notes and are not fixed. The range filed three more host-load failures: B-NR6TG2GNWA4IRIYX, B-EMEVXT7YPIUHKKVM and B-DK4TGFGXNF4FHYD2.

## Holding
- **Review 36's fixes landed:** finding 1 (PILLARS' two sentences, D-4DCU, D-RU5O, D-P3OJ's term, `test.sh`, `mise.toml`, `mise-tasks/test`, `ci.yml`); finding 2 (`scripts/suite-measure.sh`, its test in `measure-test.sh`, AGENTS.md naming the command); finding 5 (B-FMXA into B-FOYA, B-FUDE deleted, B-QXMC noted, D-XZPK repointed); finding 6 (no new item has a TODO Notes; B-7CQM filed); finding 7 (D-CBCY's edit-burst sentence); finding 8 (B-T3QK's note); finding 9 (D-MCHY structural; AGENTS.md's check 1 and D-DIFJ agree).
- **The budget is one number:** 151 in `mise.toml`, D-4DCU's title and Decision, `ci.yml`'s comment, and the milestone's and test-shape's STATEs.
- **The check matches its decisions:** D-YFHP (the factor written before albedo, shading and fog in `LIGHT_CHECK_GLSL`; a side held to the dimmer of its open voxels, edge and edge-on samples skipped in `check.rs#judge`); D-XDQ5 (`check_failure`, `CHECK_MOST_SKIPPED_PERCENT`, `Replica::settled`, `frames_checked`; `check_settle_frames` is content bounded at load); D-SGIR (the exponent from `MorkConfig` at init, never from the frame); D-DN5S (CI runs glow, glow-unlit and both darkened runs).
- **Fog matches D-UHPLHWSKSBGO7K5L:** `sky.h#fade` hazes by the place's sky light; `lit_checked` is taken before `fade` in both stages, so fog is outside what the check judges.
- **Cornerstones:**
  - Static allocation: the check's order, oracle and grids are laid in the process block and counted in the footprint (`state.rs#check_at`, `LightCheck::bytes`); the client's readback buffer is one allocation at renderer init, in check runs only.
  - Determinism and server authority: no sim, worldgen or protocol change; `settle_epoch` is the replica's own.
  - Mods and platform: the new values are typed content; `check`, `settled`, `terrain-pages`, `terrain-cull` and the scenario parts are game-neutral names.
  - C and Rust: `mork_core_check_light` checks its pointers and counts before Rust reads them, crosses `settled` as a byte and leaves `out` untouched on error, which its test asserts.
- **One way of doing one thing:** `quote`, `remote`, `remote_run` and `strip_cr` moved to `env.sh` for deploy and suite-measure alike; `frames_seats` replaced `frames_watched` everywhere; `Part::drawn` replaced three matches in the harness; `MORK_TIMINGS`, `TIMINGS` and `frames_reported` all gained the two terrain timings.
- **The pulls:** pi flagged shot-out, poll-subtree, view-unwhole and bundle-cost as pulled from priority-3 backlog with no reason on record. The lead dropped the finding: poll-subtree, view-unwhole and bundle-cost are children of slice/limits, the owner's own slice (its Purpose: "Owner, 2026-12-09"; bundle packaging and the trials are in its Scope), and shot-out fixed a defect on main (two checkouts' shots replacing each other, B-WDALCXVYC2XSZPD5). view-unwhole's and bundle-cost's TODO Purpose is their initialize phase.
- **Refs resolve:** `dig.c#SCRIPTED_PITCH_TURNS`, `measure.c#view_whole`, `check.rs#front_chunk`, `#EDGE_MARGIN`, `#judge`, `rung.rs#Find`, `store.rs#headroom`.

## Not checked
- Anything compiling or passing beyond the lead's suite run; whether CI ran for each merge; the hosts' config, the store and the sheets on the dert shelf.
- CI's drawn Scenarios step gained four runs; its time is outside suite-times.
- The closed units' final STATEs (check, cave-fog, poll-subtree, shot-out, avatar-measure, suite-stamp), so their `perf:` lines only as the closing commits and slice STATEs quote them.
- `client/src/report.c`'s new marks, `scripts/budget.sh`, and `scripts/frames.sh` beyond the diff.
- Slices perf-hud and limits and the milestone's PLAN beyond greps; decisions other than those named.

## Calls for the owner
None new: findings 1 and 2 are practice the rules already state, and no settled call was found not to fit. Already out, each a record-against-code gap this review confirms:
- **join-split:** D-CBCY `:33` measures the join "to every wanted chunk held", and `client/src/visit.c` marks `connect-to-playable` there; `trials.json` judges `viewer.join_to_playable`, which ends at every chunk meshed (`support/world.rs` `OPENING`). One word, two moments, and every judged run fails `join` on the later one.
- **first-frame:** D-CBCY `:32` says the GPU's wake "is started at launch alongside the rest of startup"; no code does, and first-frame's Evidence shows it could gain at most 0.1 s of a 1.3 s gap. B-PYQWHCN7EXOY4HQR waits on the answer.
- **terrain-cull, beam, avatar's feel:** as their units' Next lines have them.
