# Review: slice/test-shape design (DESIGN.md, PLAN.md, STATE.md at 5bb914d8)

Reviewer: fresh, read-only. I checked the documents against the code on slice/test-shape, the records they cite, the
baseline suite log and the four CI logs in the scratchpad. Nothing was built or run.

Overall: the direction matches what the owner asked for. Wall bounds leave the suite, events replace windows, one
results store, and growth shows at merge. The inventory is careful and mostly right.

Four things are wrong in a way that would stop the design from achieving its purpose:
- the shape of the `world` scenario;
- two of the proxies, which fail or can't be built as written;
- the per-merge measured run.

There are also gaps in the inventory and the check.

Ranks: **Must** means the design is wrong or won't achieve the purpose. **Should** is a real gap that has a clear fix.
**Nit** is wording or accuracy.

---

## Must

### 1. The `world` scenario as specified won't fit 12 s, and its measure mode measures its own clients

**Where:** DESIGN "Shared scenarios / `world`" (World row; Check mode target ≤ 12 s; What it measures). The Inventory
rows for `a_join_among_seven…`, `the_client_view_distance_walked…` and `eight_players_opening…`.

**Problem.** The design puts eight in-process `ScriptedClient`s that mesh at the full 128 m × 48 m view distance into
one test. That test also absorbs:
- the join among seven, where the joiner opens the client's default view distance;
- the viewer's straight walk at the default view distance;
- walk, build, desk, roof and edit-drawn.

There are two problems with that.

(a) **The suite time.** The two parts it absorbs are already the slowest tests on their own:
- the join among seven takes 10.7, 11.3 and 25.6 s (abort) on CI, and 21.9 s on deb15;
- the view distance walked takes 11.2, 12.3 and 18.2 s on CI, and 18.6 s on deb15.

The sources are the SLOW lines in test-shape-ci-485*.log and test-shape-suite.log. Their sum is already above 12 s
before walk, build, roof and the rest. Opening eight full view distances in one process on a 4-vCPU runner is much
heavier than today's eight at 40 × 24. The 54 test-seconds the target is set against also doesn't add up: 13.8 + 11.7
+ 10.7 + about 2 is about 38.

(b) **The measure mode is contaminated.** Today's eight-player tests use a 40 × 24 view distance on purpose: "short
enough for eight clients in one process" (world.rs:916-921). L-2F3F3OPZ7SQ2PKS6 records that in-process clients turn
wall figures into scheduler figures.

In measure mode the design judges `load_overruns == 0`, `missed_ticks == 0`, lateness, the slowest join of eight,
remesh frames and pump p99. With eight in-process clients each meshing 128 m on the reference machine's 4C/8T i7, those
figures measure the scenario's own clients starving the server, not the server. D-CBCY4M2MH23FPM7A's "join to playable
within 5 s" is about one client, and so is its 3 ms pump share.

**Fix:**
- Keep the seven other players at the short view distance (or have them follow without meshing). Only the viewer
  opens and walks the 128 m view.
- Before setting any target, measure a prototype of check mode on CI and set the target from that run.
- Make the two-test split the default rather than a fallback, for example `world::meet` and `world::change`. Keep the
  viewer's 6-chunk walk (item 8) where its 18 s can run beside other tests, not inside one serial story.
- In measure mode, take the per-client figures (join, pump, remesh) from the viewer alone. Say in the design that
  missed ticks and overruns are judged under the scenario's own client load, or run the headless players out of
  process.

### 2. The proxy for `a_pushed_back_client_s_inputs_arrive_in_time…` makes every input refused

**Where:** Inventory, world.rs:415 row ("inputs sent 30 ticks ahead … `inputs_refused` K").

**Problem.** The content's input lead is 15 ticks (content/local/server.libsonnet:37 `"input_lead_ticks": 15`). The
pilot refuses an input "stamped further ahead than the content lets it" (server/src/pilot.rs:3; sim.rs:894-902), and
its queue holds `input_lead_ticks + 2` (sim.rs:359). Stamping 30 ticks ahead therefore makes `inputs_refused > 0` on
every host. The assertion the row keeps as **K** fails deterministically, and the test no longer exercises the path it
exists for.

**Fix:**
- Read the lead from the welcome (`view().input_lead_ticks`, as walk.rs:155 does) and stamp at `lead - 1` (14 ticks,
  about 470 ms), keeping both `inputs_late == 0` and `inputs_refused == 0`.
- Say that this is a margin, not host independence. A loopback delay past 14 ticks is real starvation, which is what
  the test is about.

### 3. The allocation proxies can't be built as described, and the event they wait on can come before the free

**Where:** Inventory rows for allocation.rs:473-545 (`settled`, `connections_dropped`), allocation.rs:480 (the fetch),
and `serving_content_…` (floors). DESIGN "How a count stays deterministic".

**Problem.**

(a) **"The count of live blocks in the group at least a quarter payload in size is 0 at that event."** The counting
allocator keeps only per-group totals. It attributes a free to the group of the thread that frees, not the group that
allocated (test-support/src/lib.rs:120-136, `count_free` uses `group_of_this_thread()`). There is no per-block size or
owner record, so "live blocks of size ≥ X in group G" can't be computed. A payload allocated on a `ClientNetwork`
thread and freed on the pump thread would either never leave the count or leave the wrong group's count. This is the
same cross-thread attribution that may have caused the CI 48548226154 reading in the first place.

(b) **`connections_dropped`, "bumped when a connection's state is freed".** The transport is quinn 0.11
(core/Cargo.toml:16). quinn frees a connection's state in its own endpoint driver after a drain timer (3 × PTO), and
mork has no hook at that free. A counter bumped in mork's own Drop of its session wrapper is the brief's own failure
mode: an event emitted before the free, on another thread. `Endpoint::open_connections()` falls when the handle is
removed, which is also before the driver task's buffers drop.

**Fix:**
- For (a), add a process-wide, size-keyed counter to the allocator: live allocations of at least N bytes, increment
  on alloc and decrement on dealloc (the Layout gives the size on both). It is independent of the thread. Read it as a
  delta from the baseline at the stage event. State the threshold, a quarter payload, in the test.
- For (b), name the hook before promising the event. If no ordered hook exists, don't assert floors on the network
  group's total bytes at all. Assert the size-keyed large-block count, which transport buffers don't reach, and make
  the byte floors a `report`.
- Update the Harvest learning ("a count is host-independent only when read after an event…") with the caveat "an
  event the code emits after the free, on the thread that frees".

### 4. "After every merge" is not workable for this drive. Its justification misreads a learning, and the way it answers a regression points at a closed unit

**Where:** DESIGN "The measured run / When" and "Comparing". The Draft decision's Decision and Consequences.

**Problem.**

(a) **Rate.** main took 27 merges on 2026-12-10 by 13:41 and 104 first-parent merges since 2026-12-09
(`git log main --first-parent --merges`). Each measured run costs:
- a release bundle build on deb15, competing with three parallel agents' builds;
- a wait for a quiet reference machine, which is shared with other projects and can take up to
  `TEST_QUIET_WAIT_SECONDS` (an hour; D-4DCUEZRCVRYPM5K4);
- the design's own estimate of 6 to 10 minutes there.

At about two merges an hour, the reference machine would be busy with `scenarios` most of the day. The units' own
deploys and the trials would queue behind it. The coalescing fallback ("the next merge's run covers the range") would
be the normal case, which removes the stated benefit: "a regression names one merge".

(b) **The learning.** L-FXJDTYU3CTE6LPPL says only commits from before 1d6fee58 (2026-12-09) can't be measured, because
their deploy takes no lock. Every later commit can be bundled and measured afterwards, so the claim "the comparison has
to happen at the time" is false. Bisecting a regression later is possible.

(c) **Owning a regression.** "It is named … in the merged unit's `perf:` line, which must explain it." Units are
finalized and closed on their branch before or at the merge: dc892514 "finalize", then dd1e0d09 "Close". By the time
the post-merge run reports, STATE.md, and with it the `perf:` line, is gone. D-N7G7P7MV55V2NHX2 has units account at
finalize. This design moves budget breaches after the merge without amending that decision.

**Fix:**
- Run `scenarios` on main's head when the reference machine is free, with runs coalesced. Skip merges that touch no
  runtime code (records, docs, scripts, tests only).
- On a flagged regression, bisect with bundles of the commits in the range, which (b) shows is possible.
- The lead files one performance backlog item per regression or breach, naming the range or commit.
- Amend D-N7G7P7MV55V2NHX2, or say in the draft how a post-merge breach is owned.
- Keep the "pending" mark in the drive log and the overarching review's count of unmeasured ranges.

---

## Should

### 5. Some bounds that load can only make safer are moved out, and one proxy brings back a host dependence

**Where:** Inventory rows for `a_low_stream_rate…` (:510, :520), the burst rows (`peak_kbit`, :129, :146), and the
steady rows. The fate definition of **K** ("a bound that load can only make safer").

**Problem.** The design applies its own **K** test unevenly.

- **The low-rate stream.** The proxy "bytes over counted ticks ≤ rate × 1.5" divides bytes sent under a wall-clocked
  pacer (server/src/session.rs:296-300) by `ticks`. `ticks` excludes skipped periods (stats.rs:42-44), so on a loaded
  host that misses ticks the computed rate rises. That is a new host dependence, in the failing direction. The
  original 500 ms windows divide by the real elapsed time. The pacer doesn't bank idle time
  (pacer.rs:147 `a_pacer_that_has_caught_up_does_not_owe_the_quiet_time`), so load can only lower that peak. It was
  already **K**.
- **Burst and steady rates.** These are rate ceilings measured over real elapsed time on paced or per-tick sends, and
  load can only lower them. Moving burst to **M** and pointing at the pacer's unit tests loses the integration check
  that answers actually go through the pacer at the server and client level.

**Fix:**
- Mark the low-rate peak, the burst peaks and the wall steady rates **K** with `// wall: guard` (upper bounds that load
  only lowers). Or, if `kbit_over_ticks` is kept, divide by `last_tick()` (ticks plus missed ticks).
- Keep the integration burst check in the suite.

### 6. The wall check is leaky and unscoped, so "made mechanical" is not true yet

**Where:** DESIGN "The rule for wall time in test code". STATE criterion 2.

**Problem.**
- **Durations returned by helpers.** `rg` for `Instant::now`, `.elapsed()`, `SystemTime` and `thread::sleep` misses
  assertions on Durations that helpers return. `join`, `enter`, `pump_until` and `stand_until` all return `Duration`
  (support/mod.rs:759-843), and walk.rs:172 asserts `acknowledged < Duration::from_secs(5)` with none of those tokens
  on the line.
- **Test code inside `src`.** A file-level `rg` can't scope to test code there. server/src/sim.rs has production
  `Instant::now()` at :422 and test uses at :1524, and likewise for pacer.rs and core/src/replica.rs.
- **Other clocks.** It misses `tokio::time::{timeout,sleep,Instant}`, C tests (`now_ms`, `sleep_ms`;
  client/src/ui_test_main.c:1048) and shell tests.
- **Synthetic instants.** The marker set (guard, pace, report) has no category for an `Instant::now()` used only as
  the origin of synthetic instants (the sim `Clock` tests, the pacer tests).

**Fix:**
- Let the type system enforce "report only": the helpers return a `Wall` newtype that has `Display` and a `report`
  method but no `PartialOrd`, no `Deref` and no `Into<Duration>`. Comparing it then fails to compile.
- Keep the `rg` check for raw reads. Scope it to the `tests/` directories, `*/tests.rs` and an explicit list of src
  files with `#[cfg(test)]` modules. Add `tokio::time` and the C `now_ms` and `sleep_ms` patterns, and add a
  `// wall: synthetic` marker.

### 7. Rows missing from the inventory

**Where:** DESIGN "Inventory".

Each row below is missing or mislabelled:
- **client/src/ui_test_main.c:49, :1073, :1136.** `STOP_WAIT_MS` is 1000, and `check(ui_host_stop(host, STOP_WAIT_MS),
  "the base mod's thread ends")` asserts that a thread stops within 1 s of wall time. That is a wall bound, not a
  guard far above normal.
- **scripts/prune-builds-test.sh:167-177.** It waits at most 5 s (50 × 0.1) for the `sleep 60` process to be in its
  folder before the prune looks. That process also lives only 60 s. On a loaded host both decide the outcome.
- **allocation.rs `a_leave_and_a_join_that_reuse_a_seat…` (:409, :416).** It is marked **K**, but it uses
  `pump_for(WARM_UP)`, two 4 s wall windows, as its warm-up and its "join done" point. That is the settle-window shape
  the design rejects. It needs a **P**: wait on an event, such as the returning client stepping (`walk_to` already
  does) and `seats_taken`.
- **Product timers live in every server test.** These are `join_patience_ms` 5000, `idle_timeout_ms` 10000 and
  `content_patience_ms` 30000 (content/local/server.libsonnet:5-7), `DECLINE_PATIENCE` 2 s
  (core/src/net/server.rs:79), and the test Listener's 10 s idle (support/mod.rs:1196; capi/tests/c_api.rs:377). A
  client starved for 5 s during a join is let go, and the test fails for the host's sake. The fate of each should be
  stated, for example raised in the test content, or **G** with the reason it can't fire.
- **Missing K rows.** These are server/src/residency.rs:472 (a slow-thread test; **K**) and link.rs's
  `ended.age >= …` (monotonic; **K**).

### 8. The walk, build and viewer proxies lose what their tests were for, or still depend on timing

**Where:** Inventory rows for world.rs:845-906, :1766-1768 and :1350-1451. The `world` Check mode ("walk and build 60
each").

**Problem.**
- **Walk.**
  - 60 ticks at 5 m/s (content/packs/mork.body.libsonnet:45) is 10 m, less than one 16 m chunk. The test's purpose,
    "far enough … to have crossed several chunks into ground that was not held" (world.rs:848-850), with
    `stalled_walking == 0`, is lost.
  - "≥ 90 % of walk speed per applied input" contradicts the comment that "a wall of the terrain stops some of them
    short". Intent also persists between inputs (pilot.rs:4-5), so metres per *input* is ill-defined.
- **Build.** "Only the expected denials" depends on timing: denials such as Unseen follow where a moving player stands
  when the build applies, and how current the client is (L-E6KBK27TNMYCECM4; L-IR7E26O44WORR6HL: Unseen counts spread
  from 31 to 158).
- **Viewer.** The viewer's 6-chunk walk by `look_from` at 30 frames a chunk checks `chunks_let_go > 0`,
  `out_of_pages == 0` and `chunks_wanted ≤ resident`. "Player 0 walks straight" for 60 ticks replaces none of that.

**Fix:**
- Walk enough ticks to cross at least 3 chunk edges, or start the walkers at chunk edges. Assert mean metres over the
  ticks walked against the current 12 m-in-10 s ratio, not a per-input speed.
- For builds, assert the accounting identity (applied + denied + unstored + stalled == sent) and that every denial
  reason is in an allowed set. Don't fix the counts per reason.
- Keep the viewer's walk as its own test, or as a viewer step with the same 6 chunks and the same assertions.

### 9. The phases don't compose as listed, and whether each test is merged or kept is ambiguous

**Where:** DESIGN `world` Phases. The Inventory rows for roof, desk (`an_edit_costs…`, `a_tick_full…`), drawn and
`clients_agree…`. "How the checks share setup".

**Problem.**
- **The roof.** Its property is "a roof above what a client follows, which no chunk of it is ever sent for", with a
  client following 27 chunks (world.rs:648-658). At 128 m the roof is inside the view, so the property is gone.
- **Walk then build.** The walk diverges the players, then "build, in view of the others" needs them together.
- **Lossy-link variants.** The dig and `clients_agree` tests on a lossy link have no place in one `world`.
- **Merged or kept?** The inventory gives roof, desk, drawn and `clients_agree` "**M** `world` (X phase)" fates but
  never says whether those suite tests are deleted. If they stay, the world phases duplicate them in check mode and
  cost suite time. If they go, the roof argument above applies.
- **One failure hides the rest.** The panic hook aborts the process (D-LBWFFPODJ6TRMWGB), so the first failing phase
  hides every later one.

**Fix:**
- Add a "merged into `world` / kept as is" column to the world.rs table. Delete nothing a phase can't hold.
- Make the link conditions and the capacities parameters of `world`, so the lossy and pushback cases can be variants
  rather than "a reason not to be a phase". The design already says "Variants are the same scenario with other
  parameters".
- Have phases return checks rather than assert, and assert once at the end, naming every failed check by phase. Skip a
  phase whose precondition failed, and name it.

### 10. Thread-CPU limits: the claimed host independence is not measured

**Where:** Inventory "tick split" (debug at 33 ms); the rows for `an_edit_costs…` and the pump p99. Owner question 5.

**Problem.**
- **CPU time inflates under load.** It grows on SMT siblings and at lower all-core frequency, and in a VM by steal
  time where the kernel doesn't subtract it.
- **The edit share's headroom.** The per-edit share in debug is 33.3 ms / 24 = 1.39 ms against 0.52 ms measured
  (D-RST3TMLDWCF77PJZ), about 2.7×.
- **The pump.** Per-pump CPU depends on the backlog: a test thread scheduled less often pumps more events per call, so
  its CPU p99 follows scheduling.
- **The history.** "Never seen to flake" covers about two days: tick-cpu merged 2026-12-08 22:17 (2b8620be). The 43 ms
  p99 failure in STATE Notes predates it.

**Fix:** record the debug CPU figures for each coarse limit on CI and on deb15 at load (the logs already print them),
and set each limit at 3× or more the worst seen. Bound the pump's per-call work, or drop its debug p99 limit. Put the
numbers under owner question 5.

### 11. The regression rule won't catch creep, and its noise estimate is optimistic

**Where:** DESIGN "Comparing".

**Problem.**
- **Creep.** Comparing with the previous valid run only lets a 10 % slide a merge pass forever, and a regressed run
  becomes the next baseline.
- **Short p99s.** A 10 s walk at 30 Hz has 300 ticks, so its p99 is the third-largest sample, far noisier than the
  desk-cap figure the design cites (4.86 to 4.88 ms). The same goes for "slowest of eight joins".
- **"The spread".** "The larger of 15 % … and the spread (min and max of the last five)" doesn't say how a range
  becomes a threshold.

**Fix:**
- Compare against the median of the last N valid runs on that machine, and also against a pinned anchor run that
  moves only by the owner's or lead's choice.
- Set the threshold as k × the median absolute deviation, or the larger of the percentage and the range width.
- Require a minimum sample count per percentile figure (longer spans, or p95 where the count is short).

### 12. Dropping CI's 105 s hold leaves no per-merge limit on suite time, and the growth figure is noisy

**Where:** DESIGN "CI after the change"; owner question 2 (recommended a); "Growth visibility".

**Problem.** The owner's first aim is no runaway suite.
- **No per-merge gate.** The design's only per-merge gate on suite time is CI's 105 s, and it removes it. The 120 s is
  judged only at overarching reviews and milestone measures, and needs a quiet deb15 (at most 7 % others' CPU). deb15
  runs at load 11 to 34, and suite-stamp's judged run is still waiting on the owner. In practice nothing would hold
  the suite between rare judged runs.
- **Noise.** CI test-seconds swing a lot from run to run: the whole suite took 102 to 138 s over 19 runs
  (D-4DCUEZRCVRYPM5K4). "The change in test-seconds against main's last run" will mostly be noise.

**Fix:**
- Recommend owner option (b), a tripwire, or a deterministic growth gate in its place: test count, and server-starting
  tests added without a stated reason.
- Report test-seconds as a rolling median over main's last N runs.
- Make the per-test allowance list a ratchet: a new test over 5 s must be named in an allowlist file that review sees.

### 13. The rule for adding a test has no mechanical check, unlike the wall rule

**Where:** DESIGN "Growth visibility / The rule"; Approach item 4.

**Problem.** The owner's worry is exactly that "a rule alone won't hold" (DESIGN:38). The design makes the wall rule
mechanical ("a check enforces this, so the rule needs no one to remember it"). The rule that answers the owner's main
worry, extend a scenario first, rests only on review and a doc comment.

**Fix:** a check.sh rule that refuses a `#[test]` in server/tests whose body starts a server (`start_server*`) or a
`ScriptedClient`, unless its doc comment carries a `Not a phase:` line. Better still, keep a counted allowlist of
server-starting tests that may only shrink unless the diff adds an entry, so the merge diff shows each new one.

### 14. Draft decision: missing amendments and a few form problems

**Where:** DESIGN "Draft decision".

**Problem.**
- **D-CBCY4M2MH23FPM7A's Decision, not only its Consequences.** The Decision says every budget is "measured … by the
  standing frame scenario and the bench". The design retires bench.
- **D-RST3TMLDWCF77PJZ.** DESIGN:335 says it "keeps its reason, build-and-run speed". Its recorded Why is "The tests
  measure the game's timing", and its Consequences say release-only bounds are "held in the release world run". Both
  change, so it needs an amendment.
- **D-N7G7P7MV55V2NHX2.** It needs an amendment too (item 4c).
- **D-4DCUEZRCVRYPM5K4.** The draft amends its CI bullet as if owner question 2 were already answered (a). It should
  be conditional on that answer.
- **Form.**
  - Front matter has no `read_if`.
  - The Decision carries "how": the exact commands, "after every merge to main", "one budgets file" and the
    check's mechanism. dev-proc allows only why and cues in durable records, so move these to refs or drop them.
  - "Merges … the overarching review reads the trend" is process, which belongs in AGENTS.md, with the decision
    referring to it.
- **Cornerstones.** No conflict found. D-PSG42SGCEEZ762OS's counting-allocator tests stay, and D-276Z5EFVMZJ73CIW is
  used correctly.

**Fix:** add the three amendments, make the D-4DCU one conditional, and add `read_if`, for example "you add a test",
"a test asserts a time", "you judge a performance figure", "you add a phase to a shared scenario". Move the commands to
refs.

### 15. PLAN: one step can't pass, one is too large, the order delays the rule, and criterion 5 contradicts itself

**Where:** PLAN steps 2, 3, 4, 6 and 7; STATE criterion 5.

**Problem.**
- **Step 2.** It lands the wall check, which refuses unmarked reads. The outcome-deciding windows are removed only in
  steps 3 and 4: allocation.rs `settled` and `pump_for`, world.rs `walk_for`, `steady_kbit` and `settled_light`, and
  the `leaving_while…` sleep. Step 2's check therefore fails on main, or it marks those windows as guards, which they
  are not.
- **Step 3.** It covers new counters in the network runtime (server and client), a new allocator counter and about 15
  test rewrites across four crates. "Two parts" is still too big to review well.
- **Step 6.** Visibility and the rule come last. While the slice runs, three parallel agents keep adding tests, and
  steps 3 and 4 can't show their effect except through raw nextest output.
- **Criterion 5 and step 7.** "Three whole-suite runs … under other sessions' load … within 120 s" contradicts
  D-4DCUEZRCVRYPM5K4, which judges 120 s only on a quiet, locked run. A loaded suite is not expected to fit 120 s.
- **Step 4 and slice/limits.** Step 4 re-points `players_limit` and moves trials.json's budgets. That belongs to
  slice/limits, which is awaiting the owner and whose design keeps "one home per number" in trials.json. STATE Out
  says "The trials' walks (slice/limits)".

**Fix:**
- Give step 2's check a temporary allowlist file of the known windows, which steps 3 and 4 empty (an empty list is
  then part of criterion 2).
- Split step 3 into: 3a, tick split, rates and release-only gating; 3b, the allocator and event counters (item 3);
  3c, the races (supervise FIFO, wait.rs clock, terrain, `leaving_while…`).
- Move step 6, or at least `suite-times` and the AGENTS.md rule, to just after step 2.
- Split criterion 5: three loaded runs pass with no rerun, and separately one measured quiet run is within 120 s (or
  defer that to suite-stamp).
- Agree the budgets move and the `players_limit` change with slice/limits, as a line in its STATE.

### 16. `HANG_GUARD` and the CI abort: a hang is not ruled out, and the test-level guard becomes the new wall bound

**Where:** DESIGN "The rule for wall time" (`HANG_GUARD` 60 s); PLAN step 2 "Done when".

**Problem.**
- **What the abort says.** The CI abort says only "the view distance did not open" (test-shape-ci-48538913471.log:778),
  with no progress. The runner had no outside load. Its contention was the suite's own: the priority-10 override
  starts every mork-server test first, together, on 4 vCPUs (.config/nextest.toml). That makes slowness likely, but
  an intermittent stall such as a lost want isn't ruled out, and a 60 s guard would just make such a stall fail 40 s
  later.
- **The test-level guard.** The merged `world` test makes nextest's `terminate-after` (120 s a test) its effective
  wall bound. On a loaded host the merged test could take a large share of that, which is the 2× pattern the design's
  own Harvest learning warns about.

**Fix:**
- Make `HANG_GUARD`'s panic print the waited-for progress (for example chunks meshed of the total) and its last change
  time, so a hang and slowness tell apart.
- Give the world test its own nextest override (for example `terminate-after = 30`, 300 s).
- Consider lowering priority-10's simultaneity, since the merged test removes most of the reason for it.

### 17. The players trial is not "`world` at N players"

**Where:** Inventory `players_limit` row; `world` Variants.

**Problem.** The players rung seats N players walking one shared circle so that "each sees all the others, which is the
worst case for replication" (world.rs:1015-1025). `world`'s phases are built for eight: 4 strangers and 4 known, "the
last one among seven idle", diverging walks. They don't scale to rungs from 1 to 64, and none of them is the
all-see-all circle. Making the rung "`world` at N" changes what the trial measures, inside another slice's scope.

**Fix:** keep `players_limit` as is, or add a `gather` phase (the circle) to `world` and have the rung run only that
phase at N, agreed with slice/limits.

### 18. `frame` isn't "written once with two modes", and the drawn side's own accretion is left out

**Where:** DESIGN "`frame`: the drawn client"; Approach item 2.

**Problem.**
- **Separate code.** Check mode is the suite's window steps and CI's Scenarios step. Those are separate scripts from
  the `frame` run's visit: doll-grounded, sky × 4, crowd, pitch, walkers, action and first-person (ci.yml:108-121).
- **The same accretion.** That is ten visits, one per feature, the pattern the owner worries about. bundle-run.sh now
  names 21 runs.

**Fix:** say plainly that frame's check mode is separate code today. Inventory the drawn evidence scripts, and either
plan folding them into the frame visit, as steps with shots, or state why they are out of scope and file it.

---

## Nit

19. **DESIGN "Problem"** says "CI's whole suite reads 119 to 122 s of its 120 s". CI holds 105 s on the undrawn steps;
    the 120 s is the build host's budget (D-4DCUEZRCVRYPM5K4).
20. **"Six world.rs tests merge … four suite tests"** and the "54 test-seconds" don't reconcile with "the joins test
    and the view distance walked join `world` as phases too". Six suite tests merge, and the arithmetic should list
    them.
21. **`kbit_over_ticks` cites stats.rs:31.** That is `EndedTraffic.sent_bytes` (ended connections). The live
    per-connection counters behind `sent_kbit_per_s_since` are the ones to use.
22. **The pacer tests are "on tokio's clock".** They use `std::time::Instant` with synthetic offsets
    (server/src/pacer.rs:85 onward).
23. **Results branch.**
    - It isn't "versioned with the code it measured": an orphan branch shares no history.
    - Keeping the machine's name in a branch of the repo sits uneasily with D-RU5OXNOXJ2EKDEIZ ("name it only here
      and in its decision") and the publishable-repo reason in D-ZPKOLVF6FK4D3ZIK.
    - It is an exception to the owner's push rule (both remotes), which should be stated in owner question 1.
24. **terrain.rs proxy** ("the client counts the centre's answer received but held"). Name the counter, or say it is
    new. It isn't clear that the centre is "held" when no neighbour has been wanted yet.
25. **D-CBCY4M2MH23FPM7A** says "a server is sized for 8 and tested with 2". The `world` row cites it for eight players.
    Quote it accurately, or note that eight is the sized count, not the tested one.

---

## Answers to the brief's questions, in short

1. **Inventory.** It is mostly complete and careful. The missed rows are in item 7. The wrong fates are items 2, 3 and
   5 (proxies that fail or don't protect the property) and item 8 (coverage lost).
2. **Host independence.**
   - The CPU-time proxies are host-independent only up to SMT, frequency and steal, and the pump's work per call
     follows scheduling (item 10).
   - `connections_dropped` as described is an event before a free on another thread (item 3).
   - The low-rate proxy brings back a dependence on missed ticks (item 5).
3. **Shared scenarios.** One `world` with phases does lower the cost of extending, but not as specified:
   - its size makes it the slowest test and contaminates its figures (item 1);
   - the phases couple and don't compose for roof, lossy and pushback (item 9);
   - one panic hides the later phases (item 9).

   Merging the eight-player tests loses the viewer's 6-chunk walk, the multi-chunk walk stall check and, for the
   players rung, the all-see-all circle (items 8 and 17). Making link and capacities variants would let more of the
   current tests actually fold in.
4. **Measured run.** It fits D-RU5OXNOXJ2EKDEIZ, D-RD4M4XKIL3AKTVZI and the lock. The per-merge cadence is not
   realistic and rests on a misread learning, and the regression rule needs a rolling baseline (items 4 and 11). The
   results store is reasonable, subject to item 23.
5. **Draft decision.** It is close to dev-proc's form, but has no `read_if` and carries some "how". It misses
   amendments to D-RST3TMLDWCF77PJZ, D-N7G7P7MV55V2NHX2 and D-CBCY4M2MH23FPM7A's Decision. It conflicts with no
   cornerstone (item 14).
6. **PLAN.**
   - Step 2 can't pass as ordered.
   - Step 3 is too large.
   - The rule and visibility come too late.
   - Criterion 5 contradicts itself.
   - Step 4 crosses into slice/limits (item 15).
7. **Over-engineered or missing.**
   - Nothing is badly over-engineered. Making `world` the players trial is the one stretch.
   - Missing:
     - a mechanical check for the add-a-test rule (item 13);
     - a per-merge limit on suite growth (item 12);
     - the product's own wall timers inside tests (item 7);
     - the drawn side's accretion (item 18).

## Verdict

**Needs another design pass.** Items 1 and 4 are structural: the scenario's shape and the measured run's cadence and
ownership. Items 2 and 3 are proxies that fail or can't be built as written. The rest are fixable in the same pass. The
direction, the inventory's method, the event-not-window rule, the results store and the growth summary are sound and
should be kept.
