# Overarching review 36 (2026-12-11), range 49fa6f2b..6fba6059

Scope: fix/review-35, task/step-ease's close, task/roof-phase, task/digest-gate, D-P3OJF4OCK3VFPXCE with its AGENTS.md lines, slice/test-shape step 6's fixes, and the records around them. Read-only: nothing built, run or measured; no git commands (`.git/logs/HEAD` was read as a file, for the order of the merges). All six cornerstones, PILLARS.md and review 35's report were read.

**Findings: 0 Must, 5 Should, 4 Nit.**

## Findings

### 1. Should — D-P3OJ moved where the suite is judged, and the pillar, two decisions and the scripts still say the build host
- **Check:** 1, 2, 3 and 4; PILLARS Zero drift ("replace superseded text").
- **Evidence:** `D-P3OJF4OCK3VFPXCE:18` puts the measured run on a measuring host apart from the build host; `AGENTS.md:40-41` follows it. These still say the opposite:
  - `PILLARS.md`, "The cycle stays lean": "the whole suite is judged on the build host, where the cycle runs". "One reference machine" has the same clause: "judged where the cycle runs (below)".
  - `D-4DCUEZRCVRYPM5K4`: the title (`:26`), the Decision's first bullet (`:32`, "judged on the build host … the build host's measurement lock"), Why (`:39`, "the build host judges the rest") and Consequences ("shows only in a build-host run").
  - `D-RU5OXNOXJ2EKDEIZ`, Decision, second bullet: "D-4DCUEZRCVRYPM5K4's suite budget is judged there"; its Consequences: "its first measured run on the new build host is its new baseline".
  - `scripts/test.sh:6-8`, `:50` ("--measured is for the build host") and `:174` ("held to on the build host"); `mise.toml:42-43`; `mise-tasks/test:2`; `.github/workflows/ci.yml:90`.
  - test-shape `STATE.md`: criterion 5, Scope's Out line and Context ("120 s on the build host"). suite-stamp `STATE.md`: criteria 2 and 5, Purpose.
- **Linking:** D-P3OJ's Context says what D-RU5O decided, but it carries no `supersedes` and neither older decision points at it. A reader of D-4DCU (structural) or the pillar gets the old rule with no cue.
- **Term:** D-P3OJ says "development host" five times; AGENTS.md, PILLARS and the code say "build host" for the same machine.
- **Wrong side:** the older records, the pillar and the comments. D-P3OJ is the owner's newest word, and its Why (the gate voids nearly every run on a host at load 20 to 45) replaces the pillar's "where the cycle runs".
- **Disposition:** fix directly on main: the pillar's two sentences, D-4DCU's and D-RU5O's sentences replaced, D-P3OJ's term made "build host", and the comments in test.sh, mise.toml, mise-tasks/test and ci.yml. The unit documents go to their branches.

### 2. Should — Nothing judges the suite's 120 s today, and AGENTS.md reads as if the measuring host ran
- **Check:** 4; PILLARS "The cycle stays lean" ("judged … at each overarching review").
- **Evidence:**
  - suite-stamp `STATE.md` Next: the measuring host has no checkout setup, no lock, no command from the build host and no counted run.
  - That Next names deb15; the Log's last line (`:100`) says the host is deb19 and that deb15 "runs development workloads too".
  - `AGENTS.md:41`: "where the suite's measured run is taken and its time judged", in the present tense.
  - The brief's suite run for this review is unmeasured, on the loaded build host. The last judged run is review 35's (86 s of 120, project `STATE.md` Log), on the host D-P3OJ now rules out.
  - `scripts/test.sh --measured` judges only the host it runs on; nothing in the repo reaches another host for the suite.
- **Wrong side:** the practice, for now, and suite-stamp's Next. The decision and AGENTS.md agree with each other.
- **Host names:** suite-stamp's and test-shape's STATE name the build and measuring hosts (deb15, deb19.lan, gpc21) and host paths, which AGENTS.md and D-P3OJ keep to the untracked `CLAUDE.local.md`. Minor, as unit documents are deleted at close.
- **Disposition:**
  - The lead takes suite-stamp's Next first: set up the host, add the one command, take the first counted run.
  - Next is corrected to the host the Log names.
  - One line on the project unit says no measured suite run exists between review 35's and that first run.
  - No AGENTS.md change if the run lands before review 37.

### 3. Should — The three counted merges carry no CI run on record (third review running)
- **Check:** 4; AGENTS.md Drive (ci, integrate); reviews 34 (finding 3) and 35 (finding 6).
- **Evidence:** project `STATE.md` Log, the last five lines:
  - roof-phase "merged at c26fbc9b", digest-gate "merged at 3a204e30" and step 6 "merged at 418ca3fd" have no run id and no "main green at" line after a18a0709.
  - test-shape `STATE.md` Log for 418ca3fd gives only a build-host run ("813 passed, 103 s of 120 at load 41").
  - roof-phase's and digest-gate's unit folders are gone, so their own Evidence cannot be read.
  - The brief's `suite-times.md` compares against main's CI runs, so runs of main exist; which run proved each branch tip is not written anywhere I can read.
- **Wrong side:** the records, or the merges if no run existed; I cannot tell which.
- **Disposition:** fix directly: the lead adds each merge's run id, or dispatches CI at 6fba6059 and logs "main green at". Since it recurred after two fixes, a backlog item: the merge line's form in AGENTS.md's cadence bullet names the run id, so a line without one is visibly incomplete.

### 4. Should — The roof's clean-link refetch check follows host timing, in the suite and in the measured run, and D-XZPK does not name it
- **Check:** 1 (D-XZPKTZAKR3B25SHE, Decision, second bullet) and 5.
- **Evidence:**
  - `server/tests/world.rs:899-909`: on a clean link, `column_refetches == 0` and the deltas equal the edits.
  - `B-TTSVHDLKAKABMINS`: it failed twice at load 41 (17 and 15 refetches) and passed on rerun.
  - `server/tests/support/mod.rs:1052-1055`: the laying rate is tuned so the deltas "keep up" ("Twice, not more: more outran the clean roof's column deltas").
  - Since roof-phase the same check runs inside `scenario::world` (`world.rs:1028-1031`), where a failed check breaks the whole run (`tools/harness/src/scenarios/mod.rs:64-68`).
- **Rule:** D-XZPK names its few empirical margins and says "One that flakes moves to a measured figure; it gains no slack". This check is not among them. B-TTSV frames it as "a test that flakes under load costs every merge a rerun" and does not cite the rule.
- **Related:** `B-OR5TBSTDW5PE2OA5`, the trial test's SIGTERM wait at `tools/harness/tests/trial.rs:68`, is described as "a fixed deadline that host load can outrun". I did not read the harness's supervising code.
- **Wrong side:** the test, most likely, under the decision's own rule. Or the decision's list, if the check is meant to stay as a named margin.
- **Disposition:** a note on B-TTSV and B-OR5T citing D-XZPK's rule, so each is fixed as the walk's stalls were (a reported `roof.clean.column_refetches` figure, or an event-ordered wait), not by slack or rerun. B-TTSV's line reference and quoted message predate roof-phase's rewrite; correct them with the note.

### 5. Should — Backlog and decision cites left behind by this range's record edits
- **Check:** 2.
- **Evidence and wrong side (the records, each):**
  - `B-FOYAMUIRWG6ZJ7LT` (filed at 418ca3fd) duplicates `B-FMXAUQXJ4VPGVLQ7` (2026-12-10): both say the 1 GiB GPU-memory budget is judged on nothing on the reference machine. B-FMXA's second remedy ("report `gpu memory unknown`") shipped in step 6's fixes; its first ("read the right node's keys") is B-FOYA.
  - `B-FUDEEQK5O4WWAZNR` ("the roof's light settles on stillness") is done: `world.rs:799-808` settles on the heights held, a mesh of every chunk and the replica at rest.
  - `B-QXMC4MREPKVBUYV4` asks whether the players trial's 5 s join is the budget's join. Every judged scenarios run has since failed `join` at 5.44 to 5.56 s (test-shape `STATE.md` Evidence), and the item has no note of it.
  - `D-XZPKTZAKR3B25SHE:48` cites B-6CKU3HWAWI3IKXAE, which fix/review-35 dropped.
  - `D-RST3TMLDWCF77PJZ:26`, `B-KUWWNEWBO6MQD4L5:11` and `B-FUDEEQK5O4WWAZNR:11` cite B-LCRKFUSRH743OFQ5, which became slice/test-shape.
  - test-shape `STATE.md` Harvest: the walk-stalls and GPU-memory lines say "for the lead to file" and are unticked, though the Log names B-T3QK and B-FOYA as filed.
- **Disposition:** fix directly on main: merge B-FMXA into B-FOYA; delete B-FUDE; note the scenario's breach on B-QXMC; point D-XZPK:48 at `store.rs#headroom` and the three B-LCRK cites at D-XZPK. The two Harvest ticks go to the branch.

### 6. Nit — Seven new backlog items have "TODO" Notes
- **Check:** 2; review 35, finding 9, again.
- **Evidence:** line 11 of B-JSKIPV35F4COEEVF, B-NA72JVMCOOWWRCKT, B-T3QKKNJTFWB4FWHF, B-NOR756USZ5J22677, B-TTSVHDLKAKABMINS, B-FOYAMUIRWG6ZJ7LT and B-OR5TBSTDW5PE2OA5.
- **Disposition:** fix directly. As it recurs at every close, the filing step should drop an empty Notes section rather than leave the template's word.

### 7. Nit — `world.burst` holds edit streams to a ceiling D-CBCY grants to chunk streaming
- **Check:** 1; AGENTS.md "budget changes stay the owner's".
- **Evidence:**
  - `tools/harness/trials.json:37-40` holds `build.busiest`, `roof.clean.burst` and `roof.lossy.burst` to 8,000 kbit/s.
  - `D-CBCY4M2MH23FPM7A:31` allows that burst "while a player crosses new ground". The roof's client stands still while 3,136 edits reach it as column deltas (605 to 611 kbit/s); the builders stand too (207 to 219 kbit/s).
  - The owner's ruling on the same sheet put `stand.busiest` under the steady 256.
- **Wrong side:** the record, which is silent. Nothing was loosened: the suite's old roof bound was the same (test-shape `DESIGN.md:187`), and the owner's add-phase answer asked for the roof to be judged.
- **Disposition:** one sentence in D-CBCY saying a burst of edits is held to the burst ceiling, once the owner agrees (Calls). B-JSKIPV35F4COEEVF already asks whether a mean over the settle is the right figure.

### 8. Nit — D-4CXQ's "stalled on none" stands beside stalls measured on the reference machine
- **Check:** 1.
- **Evidence:**
  - `D-4CXQJOFPTWSCCYRH:24`: "eight diverging walkers on rob1 were stalled on none of 2400 walking ticks".
  - test-shape `STATE.md` Evidence: 1 step stalled in the first run and 2 in run `20261211T085812Z`, with a cause found (a falling walker outruns six loads a tick).
  - The slice's Log says D-4CXQ was "left as it was"; B-T3QKKNJTFWB4FWHF does not cite it.
- **Wrong side:** neither yet. The decision's sentence is a past measurement, and the cause is open.
- **Disposition:** a note on B-T3QK naming D-4CXQ:24, so that whoever fixes the cause corrects or confirms the sentence.

### 9. Nit — Two local decisions that a pillar and structural decisions now rest on
- **Check:** 1 (importance against what rests on it).
- **Evidence:**
  - D-MCHY5XMDLE43RFHO has no importance. PILLARS' last paragraph of "The core's C API is a contract" is its rule; D-4SQBHPR4NLSROU5T (structural) cites task/digest-gate; since digest-gate every no-handle call of `capi/src/ffi.rs` depends on it.
  - D-P3OJF4OCK3VFPXCE has no importance. It changes where D-4DCUEZRCVRYPM5K4 (structural) is judged, and a pillar's sentence.
- **Disposition:** owner call, with the question already open from reviews 12 to 15 (may a review re-rank local to structural itself).

## Check 5: the suite against the rule
- **Times** (`suite-times.md`, unmeasured, loaded build host):
  - 813 tests against 812 (+1); 236.7 test-seconds against 217.3 (+19.4).
  - The slowest tests account for none of the rise: crowd is −4.8 s (23.4 of its 42.0 target), viewer −2.4 s (10.8 of 19.8), and both roof tests moved by 0.6 s or less.
  - That spread fits host load, which is my reading rather than something the figures prove.
- **Two to watch:** `dig::clients_agree_…_dig_and_build_on_a_lossy_link` went 5.7 to 8.3 s and `clients_agree_on_every_chunk_after_edits_on_a_lossy_link` 5.8 to 8.0 s, about 40 % each, while their neighbours stayed flat. Nothing I read in the range touches them. The next CI run's "Test times against main" step will show whether it is load.
- **Added test:** `trial::logs::tests::memory_is_read_from_the_end_of_a_visit_measured_or_not`, a harness module test at 0.0 s with no server, as item 1 asks.
- **Ledger** (`servers.diff`): no key gained; `world::scenario::world`'s reason was extended for the roof's two worlds. The reason holds:
  - `roof::World::start` needs `support::laying_desk` and a link's conditions (`world.rs:816-818`), and the shared world's server has neither.
  - The scenario runs them after its own server has stopped (`world.rs:1024-1031`).
  - The roof was added as phases of an existing measured test, not as a test of its own, which is item 2's path.

## Still open from earlier reviews
- **Review 35, finding 5:** no anchor is pinned and the timer is not enabled; both wait on the owner's breaches answer (test-shape `STATE.md` Next). AGENTS.md's "runs main daily" is still ahead of the practice. Every judged run fails `join` alone.
- **Review 35, finding 4, in part:** `world.edit_drawn` (4 frames) still cites `D-RST3TMLDWCF77PJZ:26`, where "4 frames" is an example; D-CBCY does not state it.
- **Review 35, finding 7:** `scripts/build.sh:12`, `:148`, `:275`, `scripts/env.sh:190` and D-OYBWMZNHOF2TQXQH still say "the world scenarios" for the world tests (noted on B-BCBM5NPZW5TPH7GH).
- **Review 33, finding 7:** B-THWLVU7EGBVZKMYO; D-CBCY still names the machine eight times.

## Holding
- **Review 35's fixes landed:**
  - D-XZPK's refs are complete and `tools/harness/src/scenarios/mod.rs` resolves.
  - D-CBCY states `world.generation`, `stand.busiest` and `desk.full_tick.cpu` with the owner's date.
  - `scripts/world.sh`'s header says it asserts no budget.
  - AGENTS.md cues `BASELINE_RUNS` and `DAILY_CAP` by symbol and says "every judged or void run".
  - `scripts/wall-check.sh`'s header no longer names the slice.
- **The digest gate matches its records:**
  - The six calls D-MCHY lists are the ones that ask `agreed` (`capi/src/ffi.rs:168`, `:207`, `:342`, `:370`, `:1120`, `:1150`).
  - The two folder calls take only bytes and say so (`:550`, `:684`).
  - PILLARS' sentence, ffi.rs's checklist, `scripts/header.sh:86-88` and D-4SQB's `decline` clause agree.
  - The three C programs that call the core ask `core_agrees` first (`window_main.c:1140`, `headless_main.c:36`, `ui_test_main.c:1198`).
  - The refusal has a test binary of its own (`capi/tests/digest_gate.rs`), as the decision's Consequences say.
- **Step-ease's close:** D-BWD3ZZNLOFHRNKOO's refs resolve (`capi/src/remotes.rs#StepLag`, `core/src/content/client.rs#step_ms`); the 200 ms is content (`content/local/client.libsonnet:15`), bounded at load (`client.rs:233`); B-F72H, B-NA72 and B-NOR7 carry what it left.
- **Step 6's fixes:**
  - Memory is printed once at a visit's end (`client/src/report.h:11`, `scripts/frames.sh:282`, `tools/harness/src/trial/logs.rs:103`), with D-PSG42SGCEEZ762OS as the reason.
  - `walk.steps_stalled` is reported and not judged in code (`support/world.rs:460-463`) and in D-XZPK alike.
- **Cornerstones:**
  - Static allocation: the range adds one process-wide flag and no pool; D-N7PZZQLOWDUEVKMN now records perf-hud's capture exception (review 35, finding 12).
  - Determinism and server authority: no sim, worldgen or protocol change in the range.
  - Mods: nothing new reaches the sim; step-ease's value is typed content.
  - Platform: `roof.clean`, `roof.lossy` and the digest names are game-neutral.
  - C and Rust: the gate narrows the seam's unsound window for a client mork did not write (D-3HPAQES75JLJC2T7).
- **Cadence:** fix/review-35 is logged as uncounted; roof-phase, digest-gate and step 6's fixes are merges 1 to 3 since a18a0709.

## Not checked
- Anything compiling or passing; whether CI ran for any merge; the hosts' config, the store and the timer.
- roof-phase's and digest-gate's unit documents (deleted), so their `perf:` lines and reviews; what closed them.
- `tools/harness/src/scenarios/store.rs`; `scenarios/mod.rs` past line 70; `capi/src/ffi.rs` past line 170 beyond greps; `capi/tests/digest_gate.rs` beyond greps.
- test-shape `DESIGN.md` and the step reviews beside it; slices night, perf-hud, limits and avatar; tasks cave-fog and avatar-measure.
- Decisions other than the cornerstones and those named; `dev-proc check`; the dert shelf's sheets.

## Calls for the owner
No new sheet is needed; these join the open ones.
- **Edit bursts (finding 7):** are a builder's and the roof's edit streams held to the 8 Mbit/s burst, as `trials.json` has them? I would confirm it, as it is the suite's old bound and the figures sit at under a tenth of it, and state it in D-CBCY.
- **Importance (finding 9):** D-MCHY5XMDLE43RFHO and D-P3OJF4OCK3VFPXCE as structural. I would re-rank both, since a pillar's text rests on each.
- **Already out on drive-calls/2026-12-11-scenario-breaches:** `join` and `system.max`. They gate the anchor, the timer and so the "Still open" item from review 35, finding 5.
