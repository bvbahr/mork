# Overarching review 38 (2026-12-11), range cd11ae18..3a8cfb16

Scope: task/view-unwhole, task/bundle-cost, task/queue-counters (records only), task/gate-startup, review 37's fixes and ranks, the owner's answers applied to beam, first-frame, bundle-cost and perf-hud, the opening of task/size-trend and slice/devtools, and the records around them. Read-only: nothing built, run or measured; the range came as files. Read in full: the log, the code diff, the records diff except review 37's report (read from the repository) and its suite-times copy, the suite-times file, PILLARS.md, AGENTS.md, all six cornerstones, review 37's report, the project Log from review 37 on, D-V5L3, limits' STATE, size-trend's STATE and L-VCVF. Read in part: `scripts/env.sh`, `scripts/frames.sh`, and the other open units' documents only as the diff shows them.

**Findings: 0 Must, 5 Should, 5 Nit.**

## Findings

### 1. Should — D-KYQJ says a merge to main records the sizes; nothing does, and the unit that would is an empty form
- **Check:** 1 and 4.
- **Evidence:**
  - `D-KYQJMLQT7PWN4AUQ:18`: "for each merge to main the sizes are kept on the dert shelf as structured data (task/size-trend)". Its Consequences say "A merge to main records the sizes", in the present tense.
  - `.work/task/U-XJF4IBSTD73GAFPH-size-trend/STATE.md` is in initialize with Purpose, Scope, Context and criteria all TODO. It was made by renaming bundle-cost's STATE with its Origin, Why and Notes removed, so the unit names neither D-KYQJ nor what it is for.
  - gate-startup merged after D-KYQJ (project `STATE.md:381`) and recorded no size.
  - AGENTS.md's integrate bullet (`:58`) has no such step.
- **Wrong side:** the decision's tense. This is the same shape as review 35's finding 5 ("runs main daily" ahead of the practice). The unit is also unreadable without the decision.
- **Disposition:** fix directly.
  - D-KYQJ's Consequences become: "Once task/size-trend lands, a merge to main records the sizes; until then only the scripts' lines carry them. A budget on either, later, is a change to this decision."
  - size-trend's Context gains: "Origin: D-KYQJMLQT7PWN4AUQ (the owner, sheet bundle-cost): for each merge to main, both archives' sizes kept on the dert shelf as structured data. Related: B-QC7NA3U4P2F2E7IH, L-MNGZW3YWSG5JLMI5."
  - When size-trend lands, AGENTS.md's integrate bullet names its step.

### 2. Should — The 160 m join moved, and three records still state the old picture as the present
- **Check:** 2; PILLARS Zero drift ("replace superseded text").
- **Evidence:**
  - `L-VCVFIH5LDN32DY64:13`, its title: "the view trial meets the workers' queue full at 160 m". The same learning's `:19`, appended in range, says "By de308a6e … 160 m refused none … 192 m is the first rung to fill the queue".
  - `L-VCVF:23`: "what share of 160 m's 5.2 to 5.6 s join the refusals cost is unmeasured, and the fixed-capacity variants (B-F5YAB3CRTBGGMUYX) measure it". B-F5YA is no longer in the backlog, and `L-O4XVKRUNRQACBUCB:16` says it "answers what L-VCVF left unmeasured".
  - Both in-range edits (`L-VCVF:19` "By de308a6e…", `L-O4XV:16` "Since then…") append to the superseded figures. Review 37's finding 9 fixed exactly this in L-VCVF's poll bullet.
  - `B-6XLF3BQTXLYEMPEQ:9`: "the 160 m join (5.2 to 6.4 s against the 5 s budget) is the view's limit". B-PHRGSAWCU2PNIIMB, added in range, says 4.78 to 5.28 s and that the limit "may have moved". Neither cites the other.
  - limits `STATE.md:24` ("What bounds the 160 m join is not established; B-6XLF…") and its Next carry no word of B-PHRG, which says "slice/limits takes the whole view trial again".
- **Wrong side:** the records. The measurement (queue-counters, n=12 on the reference machine) is the newer fact.
- **Disposition:** fix directly.
  - L-VCVF: title "…and the view trial fills the workers' queue first at 192 m". `:19` gives de308a6e's figures as the present and 59ddab50's as what they replaced. `:23` becomes "…pressure, not causation; a deeper queue did not shorten the join (L-O4XVKRUNRQACBUCB)", with the B-F5YA cite dropped.
  - B-6XLF gains a note: "160 m now joins in 4.78 to 5.28 s and refuses none (B-PHRGSAWCU2PNIIMB); re-take the view trial first."
  - limits' STATE Next names B-PHRG.

### 3. Should — gate-startup's merge line names no CI run, and queue-counters' merge was left uncounted on a rule AGENTS.md does not have
- **Check:** 4; AGENTS.md Drive, cadence and ci.
- **Evidence:**
  - Project `STATE.md:381` (gate-startup, "merge 3 of 3") has no CI run id. `:375` and `:376` have theirs. The unit's commits record only "check and test pass on 9c711e1e".
  - `STATE.md:379`: queue-counters "merged and closed … records only, not counted". `AGENTS.md:63-65` exempts only "a merge that only fixes an overarching review's findings".
  - B-PVB2PFGYLB4736JK (the line's form carries the count and the run id) is still open after reviews 34, 35, 36 and 37.
- **Wrong side:**
  - The run id: the practice. This is the fifth review to find it.
  - The count: the rule is short a clause. Not counting a records-only merge is sensible, and the daily-run rule already skips `.work/`-only commits, but nothing written allows it.
- **Disposition:**
  - Fix directly: gate-startup's line gains its CI run id, or "no run dispatched" if that is the truth.
  - Do B-PVB2 now. It is a one-line edit to the cadence bullet, and it has outlived four reviews.
  - Owner call 1 for the exemption.

### 4. Should — This review again has no measured suite run, and the last one predates the range's only suite growth
- **Check:** 5; PILLARS "The cycle stays lean"; D-4DCUEZRCVRYPM5K4.
- **Evidence:**
  - The brief's run is the build host's, unmeasured (93 s).
  - The last counted run is at 33816538 (132 s of 151, `review-overarching-2026-12-11c-suite-measured.md`). It holds view-unwhole and bundle-cost, but not gate-startup.
  - gate-startup adds seven whole-script cases to `scripts/measure-test.sh` (`started …`, the code diff's measure-test hunk), which `scripts/test.sh:128` runs inside the suite. Each runs play.sh, ui-screen.sh or a frame run against stand-ins.
  - The suite-times file counts Rust tests only, so nothing given to this review shows what those cases cost. The margin is 19 s.
- **Wrong side:** the practice, as in review 37's finding 1.
- **Disposition:** backlog, "Review 38's counted suite run": the lead runs `mise run suite-measure 3a8cfb16` (or later) and files the result beside this report, as review 37's was. Better, the brief of each overarching review carries it from now on.

### 5. Should — slice/devtools' constraints name two of the cornerstones that bind it and miss three, plus two structural records
- **Check:** 4 (the brief's narrow check).
- **Evidence:** devtools `STATE.md`, Context & constraints, names D-KLDR, D-XWZZ, D-B55F, D-SD7M and D-UHPS. It does not name:
  - D-3POLEMZNRYHNLS6C: flight and noclip are movement mechanisms. "Would a second game use this", game-neutral names, the choice in content.
  - D-276Z5EFVMZJ73CIW with D-EXHBTKQYWWCHTYMC: movement and collision live once in the shared core for prediction (`core/src/movement.rs` is D-276Z's ref), so a movement mode is core code on both peers, not client code.
  - D-PSG42SGCEEZ762OS: the panel's memory is in the client's frozen blocks.
  - D-3HPAQES75JLJC2T7 (structural, the lean default client) and D-WBK5FRXWG7ZVCJJW (the names).
  - PILLARS "Content holds the values": whether "debug on by default" is a content value or a build flavour.
- **Wrong side:** the unit's record, at the cheapest moment to fix it.
- **Disposition:** fix directly: add those five to the "Questions initialize settles" list, each with its one-line question as above.

### 6. Nit — Two backlog items point at B-QCG4, done and dropped in range, and at task/gate-startup as if still open
- **Check:** 2.
- **Evidence:**
  - `B-TFJJWMMNKLCORSTS:13`: "B-QCG4VN2KZZ4TX5TD … touches the same starts: do it with or before this."
  - `B-NDUF6IGMNBTIMFDF:11`: "B-QCG4VN2KZZ4TX5TD's contract, now in task/gate-startup (U-QPR3VNMTXEODUXE4)".
  - `D-ECQHIVSISCPWTPCY`, Consequences: "(backlog filed with this decision)", with no id beside it, though the next sentence names B-WE6B.
- **Wrong side:** the records.
- **Disposition:** fix directly.
  - B-TFJJ `:13` becomes: "The starts return their failure to the gate since task/gate-startup (D-V5L3RY3OGNJDL3DT's Consequences); step 2 keeps that contract."
  - B-NDUF: "Related: D-V5L3RY3OGNJDL3DT's Consequences (a startup failure is carried as the run's status)."
  - D-ECQH: "(B-NDUF6IGMNBTIMFDF)".

### 7. Nit — "Not whole at close" voids a window run, and two statements of the void rule still list only "short or never opened"
- **Check:** 4.
- **Evidence:**
  - `scripts/frames.sh:288-306` voids on never opened, not whole at close, and short.
  - `client/src/measure.h:25` was corrected in range ("short, unopened or not whole").
  - `scripts/frames.sh:47` (the header) and `D-V5L3RY3OGNJDL3DT:27` (Decision) still say "a window that was short or never opened". D-V5L3 was edited in range without this.
- **Wrong side:** the header and the decision.
- **Disposition:** fix directly: "a window that was short, never opened or closed with the view not whole" in both.

### 8. Nit — "unwhole" names two things, and the gate-startup comments use three words for one process
- **Check:** 3; D-WBK5FRXWG7ZVCJJW.
- **Evidence:**
  - `tools/harness/src/trial/logs.rs` `Unwhole` and `Logs::unwhole` cover both a window that never opened and one not whole at close.
  - `walk.rs` `Outcome::VoidUnwhole`, the report word `void-unwhole` and the walk tests' `unwhole()` mean not whole at close only; the never-opened case is `CappedJoin`.
  - The seated headless client is "seat" in `frames.sh:49` and `:243` and in measure-test's header, but "player" in `budget.sh`'s gate comment and D-V5L3's Consequences.
  - The windowed one is "client" in budget.sh and frames.sh, but "window" in D-V5L3 and measure-test.
- **Wrong side:** the code's names for the first. For the second, whichever D-WBK5 does not pick.
- **Disposition:** a note on B-BCBM5NPZW5TPH7GH: `VoidUnwhole` and `void-unwhole` to a word that says "at close" (the report word is in results archives, so decide before the owner's first report); "seat" against "player" and "window" against "client" for a stamped run's processes.

### 9. Nit — perf-hud's Evidence gives a build-host absolute path, and its Next holds a Harvest candidate
- **Check:** 4; AGENTS.md Drive (host paths live in `CLAUDE.local.md`); review 37, finding 8.
- **Evidence:**
  - perf-hud `STATE.md:157`: "Readout kept at /scratch/agent1/mork/U-GEEC7FCEUHFLLWEH-owner-profile/read.txt".
  - `:56`: "Harvest candidate: on Iris Xe the GPU's terrain pass spikes … (B- if it recurs)" sits in Next, not under Harvest, where finalize promotes or drops it.
- **Wrong side:** the unit's record.
- **Disposition:** fix directly: "read.txt in the build host's build folder, U-GEEC7FCEUHFLLWEH-owner-profile"; move the candidate to Harvest as `- [ ] backlog (perf): …`.

### 10. Nit — slice/limits' STATE shows nothing of the two children it closed in range
- **Check:** 4.
- **Evidence:**
  - limits `STATE.md` Evidence ends at poll-subtree (`:48`).
  - Nothing there says the view trial can now end `capped-whole` (D-ECQH), or that the results archive prints its size and sizes are not budgeted (D-KYQJ).
  - Its DESIGN was kept current (the records diff's limits hunks).
  - B-WE6BMSOP6SZZ4XLC asks for a line in DESIGN's "Walking the rungs" and is not on the slice's Next or Harvest.
- **Wrong side:** the STATE. poll-subtree set the pattern of one Evidence line a child.
- **Disposition:** fix directly: one Evidence line each for view-unwhole and bundle-cost, with their decisions and backlog ids.

## Ranks
None raised.
- **D-ECQHIVSISCPWTPCY, D-KYQJMLQT7PWN4AUQ, D-ZSEFQBKWHLFDFIZB: stay local.** Each is one mechanism of one unit: the walk's cap, two printed lines, two counters. No other decision or pillar rests on any of them.
- **D-V5L3RY3OGNJDL3DT** gained gate-startup's consequence and is already structural, which fits: frames.sh, ui-screen.sh, play.sh, world.sh, budget.sh and the trial driver all rest on it.
- **D-DIFJIZBEBYFBX2NZ: stays local.** AGENTS.md's check 1 cites it, but overturning it is an edit to that one sentence.
- D-RU5O and D-P3OJ are not proposed.

## Check 5: the suite against the rule
- **Times** (unmeasured, loaded build host; see finding 4):
  - 830 tests against 824; 207.6 test-seconds against main's median 219.0 (−11.4).
  - crowd 22.1 s of its 42.0 target; viewer 9.6 s of 19.8.
  - Nothing is past 1.2 × main's median. The two lossy-link tests read 5.5 and 5.3 s against 5.6, so review 37's closure holds.
- **Tests added (7), one removed, net +6, each 0.0 s and all in its module with no server (item 1):**
  - `tools/harness/src/trial/logs.rs`: `a_window_says_the_view_was_not_whole_only_where_nothing_else_is_against_it`, split out of the existing log-reading test.
  - `tools/harness/src/trial/rung.rs`: `a_void_view_rung_is_read_as_the_view_only_where_its_window_and_gate_say_so`, a pure function with a closure for the gate.
  - `tools/harness/src/trial/walk.rs`: `the_third_view_not_kept_whole_in_a_row_caps_the_trial_there`, `a_view_not_kept_whole_among_the_confirm_runs_caps_only_as_the_third_in_a_row`, `a_cap_at_the_lower_boundary_rung_in_confirm_leaves_the_limit_unsettled`, `each_state_has_its_word`. All run on the file's stand-in `Machine`.
  - `tools/harness/src/verdict.rs`: `a_view_not_whole_is_the_view_cap_only_where_the_gate_finds_nothing_else` replaces `an_unopened_window_is_the_join_cap_only_where_the_gate_finds_nothing_else`, a rename with `view_capped`.
  - Existing tests were extended rather than joined by new ones: `a_trial_holds_on_each_counted_stamp…` (`mod.rs`) and `a_first_rung_that_does_not_hold…` (`walk.rs`).
  - One to know: `each_state_has_its_word` asserts two of the states, less than its name says.
- **Shell:**
  - `scripts/measure-test.sh` gains `started`, seven cases over play.sh, ui-screen.sh, frame.sh and frame-players.sh. They extend the existing measurement-glue test and start only stand-ins: a shell script named `mork-server`, a client that exits, an `xset` that fails.
  - The archive case now also expects the size.
  - Each stand-in start fails at once (`server_log_address` returns when the pid is gone; `player_join` breaks when the player has died), so no case waits out a timeout.
  - No assertion is on wall time.
- **Ledger:** `server/tests/servers.txt` gained no entry. The range's only changes under `server/tests` are two comment cites (`support/mod.rs`, `world.rs`), and `tools/harness/tests` is untouched. No test in range starts a mork server or scripted client.
- queue-counters and bundle-cost used existing measured runs (the view trial; hand timings marked indicative), which is item 6.

## Still open from earlier reviews
- **Review 37, finding 1:** done for its own range (132 s at 33816538, B-3YKH dropped); it recurs as finding 4.
- **Review 37, finding 2 / review 36, finding 3:** the count is logged again (`STATE.md:375`, `:376`, `:381`); the run id is still missing on one line and B-PVB2 is open (finding 3).
- **Review 37, findings 3 to 9:** landed (1cc9f702, 4d184bb6, 4159cd5c, 9d1e6bf6, 837a9fc6, 08f43ae3), confirmed in the diffs. Finding 5's "check" and finding 7's DESIGN-part cites wait on B-BCBM and on night's close, as disposed.
- **Review 35, finding 5:** no anchor pinned and no timer, unchanged. It still waits on join-split, terrain-spike and first-frame.
- **Review 35, finding 4 (in part) and finding 7:** unchanged (the `trials.json` cite; "the measured scenarios" on B-BCBM).
- **Review 33, finding 7:** B-THWL. The range's edits to limits' DESIGN kept "on rob1" on two touched lines.
- **Review 36, finding 4:** B-TTSV, B-OR5T, B-NR6T, B-EMEV and B-DK4T are all still open. B-MAD5 gained a note in range.
- **First-frame:** the owner answered (judge only our code, from the GPU ready), but D-CBCY `:32` still says the wake "is started at launch". The edit is the lead's after the branch, per the unit's Next. Open until then.

## Holding
- **gate-startup matches D-V5L3's new consequence:**
  - `server_start`, `player_join` and `window_client` return rather than exit (the code diff's `scripts/env.sh` hunks).
  - In frames_run, ui-screen.sh and play.sh's shot, every `exit` that can precede the verdict now sits before `harness stamp begin` (`frames.sh:210-237`, and the diff's ui-screen and play hunks); world.sh resolves its content first.
  - Each calls `window_fresh` as its stamp begins.
  - The refs `env.sh#server_start` and `#window_fresh` resolve.
  - L-PSOF is true of the code: each start guards its own steps (`|| return 1`).
- **view-unwhole matches D-ECQH and limits' DESIGN:**
  - The third `VoidUnwhole` in a row is reread as `CappedWhole` (`walk.rs#attempt`); a mixed three ends void, and the test says so.
  - `capped-join` keeps its single run.
  - A window that is also short stays void (`logs.rs#unwhole`).
  - The gate is asked only then (`rung.rs#void_outcome`).
  - `Outcome::stamp_counted` is one exhaustive match, used by `evidence` and `pressure_at`.
  - `frames_judge` and `Logs::unwhole` name each other.
- **bundle-cost:** trial.sh's line prints the size in bundle-archive.sh's form, and measure-test expects it. D-KYQJ's figures agree with B-QC7N's note and the project Log (61.7 MB is 59 MiB).
- **queue-counters:** D-ZSEF's refs resolve (`workers.rs#submit`, `logs.rs#Queue`), and so does L-YG7P's (`measure.c#measure_frame_end`). No code changed.
- **One way of doing one thing:** `process_stop` replaced five kill-and-wait pairs (env.sh, frames.sh, first-person.sh); `frames_named` gives the visit's paths once.
- **Cornerstones:** the range touches only scripts, the harness's trial driver and comments. It makes no change to the sim, worldgen, protocol, C API, allocation, content types or UI, so nothing acts against D-276Z, D-B55F, D-PSG4, D-EXHB, D-KLDR or D-3POL. The new words (`capped-whole`, `void-unwhole`) are engine-neutral.
- **No host named in the range's code, and none added in records** apart from finding 9's path. No code or script cites a closed unit or a dropped backlog id.
- **Backlog removals are right:** B-3KNE (review 37), B-CNQQ (answered by D-ZSEF), B-N5VB and B-QCG4 (gate-startup).

## Not checked
- Anything compiling or passing; whether CI ran for gate-startup or queue-counters; the sheets and the dert shelf; the hosts' config.
- The measurement-glue step's time, and the suite's time on the measuring host (finding 4).
- The closed units' final STATEs (view-unwhole, bundle-cost, queue-counters, gate-startup) and so their `perf:` lines, beyond what the closing commits and decisions quote.
- avatar, test-shape, join-split, terrain-spike, night and the milestone beyond the diff's hunks; decisions outside those named.
- Whether test.sh's own suite stamp meets "nothing ends a stamped script between its stamp's begin and end". D-V5L3 states it of every stamped script, and gate-startup's scope was frames_run, ui-screen, play and world.
- `harness stamp-end`'s handling of a status, beyond confirming that the stamp keeps no status part (B-NDUF's premise).

## Calls for the owner
1. **Does a unit merge that changes only `.work/` count toward the three?**
   - **Recommended: no, and say so in the cadence bullet** ("a merge that only fixes a review's findings, or changes only `.work/`, does not count"). It matches what the lead did for queue-counters and what the daily run already skips, and such a merge gives a code review nothing to read. The next review's range still covers it.
   - The other option is to count it, which would have made this review due one merge sooner, on records alone.

Already out and confirmed still open: join-split's "playable" moment, terrain-cull, avatar's feel, and the limits trials on the owner's machine. No settled call was found not to fit.
