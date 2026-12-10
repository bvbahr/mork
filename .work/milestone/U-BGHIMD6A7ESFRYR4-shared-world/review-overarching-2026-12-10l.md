# Overarching review 34 (2026-12-10), range f4058807..2d673a31

Scope: fix/review-33 (2537a01c), slice/test-shape steps 4a-4c (d5ec81c9, which also carried step 3), slice/perf-hud tasks 1-4 (2478c256, a50bee83) and task 5 (f88dbc00), and the records around them. Read-only: nothing built, run or measured; git was read only through `.git/logs` and `.git/config`. All six cornerstones, PILLARS.md and review 33's report were read.

**Findings: 0 Must, 7 Should, 6 Nit.**

## Findings

### 1. Should — `world::frame_boundary::bench` starts a scripted client and the ledger refuses it
- **Check:** 3 and 5 (two slices' mechanisms meeting on main); AGENTS.md "Adding a test", item 3.
- **Evidence:** `server/tests/world.rs:2168-2170` (`ScriptedClient::start(None)` in an ignored bench, perf-hud task 2); `server/tests/support/mod.rs:233` (`ledger::hold_the_running_test()`); `server/tests/support/ledger.rs:13-25`; `server/tests/servers.txt:108` (nothing under "since 2026-12-10"); `tools/harness/src/ledger.rs:1-5`; perf-hud `STATE.md` Harvest, the task 2 and task 3 perf lines.
- **Wrong side:** the code. The bench is not in `servers.txt`, so on main it panics before it times anything.
- Nothing mechanical sees it: `harness ledger` only holds listed keys to tests that exist, and the suite never runs an ignored test.
- The seed was found by running against an empty ledger, ignored tests included; perf-hud's bench came in afterwards through the merge of main.
- perf-hud's perf figures (61 ns p50 a boundary) rest on a bench that can no longer be rerun as written.
- **Disposition:** fix directly. Either list `world::frame_boundary::bench` under "since 2026-12-10" with its reason, or have the bench build its core without a scripted client. Backlog item: "The ledger's check also runs or lists ignored tests that start a server", beside test-shape's Harvest N1.

### 2. Should — Check 5 is dark: no comparison against main can be read on the build host
- **Check:** 5 and 4.
- **Evidence:** `suite-times.err` ("none of the git remotes … point to a known GitHub host"); `.git/config` (origin fetches from the LAN Gitea, GitHub is only a `pushurl`); `scripts/suite-times.sh:26-30`; `suite-times.md` ("No run of main to hold this one against"); AGENTS.md Overarching review item 5 and "Adding a test" item 5; test-shape `PLAN.md` step 3 (unticked comparison clause); project `STATE.md:333-336`.
- **Wrong side:** the tool's assumption and AGENTS.md's wording.
  - `suite-times.sh` lets `gh` name the repository from the checkout's remote, which is not GitHub on this host, so outside CI it lists nothing.
  - AGENTS.md says the script gives "the test times of the merges' CI runs since the last review". It only holds one junit against main's last five passing runs; it cannot list the merges' runs.
- The three merge lines give local suite seconds only (72, 78, 110 s under load 37). None says the "Test times against main" step was read, as "Adding a test" item 5 requires.
- What the records do show, unjudged:
  - Tests: 737 at step 3, 741 at 4b, 793 now.
  - Test-seconds: 212.5 locally and 234.9 on CI at step 3; 258.9 in the supplied run, host unknown.
  - CI nextest: 57.5 s at baseline, 61.7 s at step 3, 70.2 s at 4a.
  - CI whole suite: 119 s, 129 s, then 151-153 s "against the 120 s it reports".
  - test-shape's PLAN says 4a-4c lower the suite's time, and its Evidence does not explain the rise or give the non-drawn figure against the 105 s hold for those runs.
- The slowest tests in the supplied run are the same world tests as before; none in the top 13 is new in the range.
- **Disposition:** fix directly. Give `suite-times.sh` the GitHub repository (for example `GH_REPO` from host config) and reword AGENTS.md item 5 to what the script does. The lead reads the 4a/4b runs' non-drawn time and records it. No ledger entry was gained, so there is no reason to judge.

### 3. Should — The merges' CI gate is not in the records
- **Check:** 4, AGENTS.md Drive (ci, integrate).
- **Evidence:** project `STATE.md:333`, `:335`, `:336` (no run id; earlier merge lines carry one); perf-hud `STATE.md` Evidence (the only CI run cited is task 1's 48609678318; tasks 2-5 cite "check and suite green at this commit's tree"); test-shape `STATE.md` Evidence (last run 48634080617 at 4b's e58b2ee9; none for 4c or the merged tip); `.git/logs/refs/heads/main` (the merge at c7d89471 is the first to carry step 3).
- **Wrong side:** the records, or the merges if no run existed; I cannot tell which.
- Line 333 says "steps 4a-4c", but the merge also brought step 3: the ledger, AGENTS.md's "Adding a test", `suite-times` and the `ci.yml` steps. PLAN says each step merges by itself.
- **Disposition:** fix directly. The lead adds the run ids to the three merge lines, or dispatches CI on main at 2d673a31 and logs it; line 333 names step 3.

### 4. Should — Merged code made records on main false, and the fixes wait in open units' Harvests
- **Check:** 1 and 2; PILLARS Zero drift; AGENTS.md "Where unit records are edited".
- **Evidence and wrong side (the records, each):**
  - D-UHPSJ722ZYLIDYK3 Consequences: "names only digits and capital letters today; function keys and a clash check … are B-VXML's". `core/src/content/keys.rs:7`, `:27-37` name F1 to F12 and list the held keys, and content refuses a clash.
  - B-VXMLRC5DXCKQLQL7:12-13: "cannot be bound until it learns more names", "kit_slot_keys [\"W\"] loads", "names no Escape for yet". All three are false now.
  - B-HFQL4VYHNZAJF3MU:8, :14: cites "a floor check fails under host load" and "the three-span growth rule (server/tests/allocation.rs)", which step 4b removed, and test-support's realloc, where the counter is now `mork-heap`.
  - D-XZPKTZAKR3B25SHE refs: `server/tests/servers.txt`, `scripts/suite-times.sh` and `core/src/net/client.rs#load_fetched` are missing; test-shape's Harvest lists them "for the lead to apply on main". `#Kbit` was applied.
- Both slices stay open for some time (an owner's play profile; steps 5 to 7), so "at close" leaves main wrong meanwhile.
- **Disposition:** fix directly on main, by the lead, now; tick the Harvest lines on the branches.

### 5. Should — Writing a profile uses mork's own Rust heap in a play frame, with no record
- **Check:** 1, against cornerstone D-PSG42SGCEEZ762OS and D-VJ4AJBXXRDPTBKNA:33 ("the Rust heap holds only named third-party exceptions … and a load's transient heap").
- **Evidence:** `capi/src/profile.rs:71-75` (`text` builds a `String` of every row kept, 3600 in base content); `:118-119` (`format!` path); `:143-166` (`prune` collects a `Vec` of paths); `client/src/window_main.c:1008-1013` (written in a frame on the key); perf-hud `DESIGN.md` Cost ("Writing a profile stalls a frame", nothing on the heap); perf-hud Harvest (no line for it).
- **Wrong side:** the record, which is missing. The cornerstone holds in substance:
  - the always-on path (row, boundary, recent figures) allocates nothing;
  - the capture is on demand, transient, and its row is marked.
- It is still the first mork-owned allocation in play that neither decision names, and the profile's own heap columns will show it.
- **Disposition:** fix directly: a Harvest decision line on perf-hud naming it (transient, on the player's asking, freed before the call returns). If the lead reads D-PSG's wording as needing the exception named there, that is the owner's (below).

### 6. Should — Review outputs behind three merges live in scratchpads (review 33's finding 6 again)
- **Check:** 4, AGENTS.md Drive (a review's stdout is saved as the findings).
- **Evidence:** perf-hud `STATE.md` Log ("findings in the lead's scratchpad", review-ph3, review-ph4, review-ph5, fix-verify); test-shape `STATE.md` Log (review-ts4, fix-verify, "the coordinator's") and Evidence ("/tmp/claude-1002/…/test-shape-suite.log (scratch)"); only `review-task1.md`, `review-step3.md` and the two design reviews sit beside the units.
- **Wrong side:** the records. The evidence for "pi verify, no Must" on all three merges will not outlive the sessions.
- **Disposition:** fix directly: save the outputs beside each unit (`review-task2.md` … `review-task5.md`, `review-step4.md`, their verifies).

### 7. Should — No measured suite run accompanies the review
- **Check:** 4, PILLARS "The cycle stays lean" and D-4DCUEZRCVRYPM5K4:32 (judged on the build host "at each overarching review").
- **Evidence:** the brief carries none; project `STATE.md:336` ("suite 110 s under load 37", unmeasured); review 33 "Not checked: the suite's time on the build host".
- **Wrong side:** practice, or the rule if a judged run per review is more than the owner wants while task/suite-stamp is open. I did not open suite-stamp.
- **Disposition:** the lead runs `mise run test --measured` and logs it, or records on the project unit why this review has none. If the rule is to be relaxed, it joins the owner's sheet.

### 8. Nit — perf-hud's documents trail its code
- **Check:** 4.
- **Evidence and wrong side (the docs):**
  - `DESIGN.md:175` cites `tools/harness/src/trial/logs.rs#TIMINGS`; task 5 moved it to `tools/harness/src/timing.rs:9`.
  - DESIGN Risks says a job's count and sum "can fall in neighbouring rows"; the Harvest decision says a boundary "takes every job whole"; `core/src/metrics.rs:173-176` says "with it or before it". The Harvest line should take the code's words before it becomes a decision.
  - Criterion 3 in the frontmatter still reads "do not move beyond run-to-run spread", while `draw` moved and the owner accepted it.
  - One Log line carries its date twice ("2026-12-10 2026-12-10 tasks 1-4 merged").
- **Disposition:** to the branch, in its next commit.

### 9. Nit — `hidden` and `capture` each name two things
- **Check:** 3.
- **Evidence:**
  - `content/local/client.libsonnet:47` (`hidden` is the level that shows nothing); `content/sets/figures-hidden.jsonnet:6` (sets level `state`, the state lines shown). Criterion 3's "shown against hidden" is therefore figures against state lines, not against nothing.
  - `capi/src/timings.rs:38` (`capture` is the row a profile was written in, the stall); `client/src/window_main.c:1008-1009` ("the row after the capture, never in a captured one": the captured frames); PLAN step 4 ("the capture key (F9)") against content's `profile_key`.
- **Wrong side:** the names.
- **Disposition:** a note on B-BCBM5NPZW5TPH7GH; rename the set (`figures-off` or similar) on the branch.

### 10. Nit — The merge lines' count is not in the stated form
- **Check:** 4, AGENTS.md cadence ("merge n of 3 since the review at <commit>").
- **Evidence:** project `STATE.md:333` ("counted 1 of 3 since review 33"), `:335`, `:336` ("since review 33").
- **Wrong side:** the log.
- **Disposition:** fix directly: "since the review at 04ff7e0e".

### 11. Nit — Unit-step cues in code that PLAN step 7 does not list
- **Check:** 4, Zero drift.
- **Evidence:** `scripts/wall-check.sh:23`; `.config/wall-windows.txt:2` ("its PLAN.md"); `server/tests/world.rs:1895` ("slice/avatar PLAN.md step 5"); D-GFA2WEPZTFD5MWA7:55 ("since slice/perf-hud").
- **Wrong side:** the comments. test-shape's step 7 removes the cues from six decisions only.
- **Disposition:** add the two test-shape files to PLAN step 7's list (branch). The world.rs line goes with step 5's deletion of that test. D-GFA2's wording is fixed directly.

### 12. Nit — The capi stub's exemption from the ledger is written only in a PLAN
- **Check:** 4 and 5.
- **Evidence:** test-shape `PLAN.md` step 3 ("capi's tests stay out of it: their `StubServer` is a protocol stub…"); AGENTS.md "Adding a test" item 3 ("outside `server/tests`, is not refused, and the review catches it"); `servers.txt:1-5`.
- **Wrong side:** the durable docs, which lack it. A reviewer following AGENTS.md would flag every new `capi/tests/c_api.rs` test, and the PLAN is deleted at finalize.
- **Disposition:** fix directly: one clause in `servers.txt`'s header or D-XZPK's Consequences.

### 13. Nit — Three backlog items still have a "TODO" Why
- **Check:** 2.
- **Evidence:** B-JPHANYAIHKHJXK7W:8, B-K3GURC46QJ4OI7DU:8, B-WFJSH6YEFUK3QFE3:8. They are older than this range; review 33's list missed them.
- **Disposition:** fix directly.

## Still open from review 33 (not new)
- **Finding 7:** B-THWL2U7EGBVZKMYO tracks the records that name the reference machine. Project `STATE.md:334` and the reflog's commit subjects add more ("rob1's display").
- **Finding 9:** on B-BCBM5NPZW5TPH7GH, as dispositioned.

## Holding
- **Review 33's fixes landed:**
  - B-NOUKL7RDO6IDEGU6 is filed.
  - B-W4TQ and B-WCS5 carry the facing note.
  - D-HR6SQVUPUB32GVK5 is recorded and mouse-look closed.
  - AGENTS.md's cadence has the review-fix clause.
  - `scripts/bundle.sh:13` cites D-PWALBU6IOERJVPIA.
  - "look intent", "rob1, the build host" and the dropped B-NQ3Y id are gone.
  - D-CBCY's and D-RST3's step sentences match `support/mod.rs:1192` and `.config/wall-windows.txt`.
- **Cornerstones:**
  - Static allocation: the frame ring is a declared capacity in the process block (`frames_kept`, bounded), overwritten and never grown; the boundary and the recent figures allocate nothing. See finding 5 for the capture.
  - Determinism: no sim or worldgen change in the range.
  - Server authority: the profile and figures are the client's alone.
  - Mods: the figures are C's debug text, not the Luau UI, and no script is sent.
  - Platform: the new names (`MorkTiming`, `MorkRecent`, `MorkHeldKey`, `MorkProfileCause`) are game-neutral.
  - C and Rust: the client parses no content; both keys, the cycle, the cadence and the ring's size cross as `MorkSettings`.
- **C API contract:** the new calls write `out` only on `Ok`; `why` is written on every return of `mork_core_write_profile`; codes cross as `u32` and are checked (`from_code`); `invert_pitch` and `measured` are bytes.
- **Content holds the values:** F3, F9, the window, the cadence, the rows kept and the profiles kept are in `content/local/client.libsonnet`; `window_main.c`'s held keys are asserted against the core's list.
- **One source:** `TimingLine` is formatted in one place; the harness's `TIMINGS` and heap columns are held to the core's by tests; the suite's play step has the real client write and the harness read.
- **The ledger:** 99 seeded entries (7, 3, 2, 10, 51, 26), matching PLAN step 3; none gained since; the three "no net heap" names are tracked for step 5.
- **Wall windows:** the 4a, 4b and 4c sections are gone from `.config/wall-windows.txt`; what remains is "4a, then 6", step 5's and `players_limit`'s, as STATE says.

## Not checked
- Anything compiling or passing; the generated header; `scripts/wall-check.sh`'s reader; `mork-heap`'s allocator.
- Whether main's CI ran at any merge in the range (no git, no gh).
- `client/src/figures.c` and its test; `tools/harness/src/profile.rs` beyond its head; `core/src/content/client.rs`'s bounds.
- test-shape `DESIGN.md` past line 336; slice/limits, avatar, night, night-tune, step-ease and suite-stamp.
- Decisions other than the cornerstones and those named; learnings other than by grep.
- The dert shelf's sheets; `dev-proc check`'s format rules.

## Calls for the owner
- **profile-heap (finding 5), only if the lead does not settle it as a Harvest decision:** may a capture the player asks for use transient Rust heap in a frame, named as an exception under D-PSG42SGCEEZ762OS, or must it format into a block-held buffer? I would name the exception: the always-on path is clean and the capture's row is marked.
- **suite-judged-per-review (finding 7), only if the rule is to change:** keep "a measured suite run at each overarching review", or move it to each milestone measure while suite-stamp is open.
