# Review 2: slice/test-shape design pass 2 (DESIGN.md, PLAN.md, STATE.md at 4ddc2eea)

Reviewer: fresh and read-only. I checked the revision against review-design-1.md, against the code on slice/test-shape,
against quinn 0.11.12 and quinn-udp 0.5.16 in the cargo registry, against the scratchpad's CI and suite logs, and
against the decision records on main. Nothing was built or run.

Overall: pass 2 is a real revision, not a set of mentions. The `world` split, the input margin, the cadence and its
ownership, the ledger, `Wall`, the merged/kept column and the owner questions all answer their findings in substance.

One Must remains, and it is the same finding as R1-3:
- The size-keyed allocator count can be built.
- But its premise ("a threshold above every transport buffer and at most a quarter of the payload") is impossible for
  the test it is meant to fix. The payload is about 24 KB, and each join opens a quinn endpoint whose receive buffer
  is one 3 MB block.

Most of the new Shoulds are about the owner's central worry:
- the phases have no time bound, so the runaway moves into one serial test;
- the ledger as described breaks the bundled `world-test`;
- the `Wall` type leaves the product's own wall statistics open;
- the rate ceilings rest on an argument the pacer doesn't support.

Ranks: **Must** means the design is wrong or won't achieve its purpose. **Should** is a real gap with a clear fix.
**Nit** is wording, accuracy or a small build detail.

---

## Must

### 1. The size-keyed count can't tell a kept payload from the transport's buffers (R1-3 not resolved)

**Where:**
- DESIGN "How a count stays deterministic" (the three bullets);
- the Inventory rows for allocation.rs:480 (the fetch) and `serving_content_…`;
- PLAN 4b;
- Risks ("the control fails first").

**Evidence.**

*The payload is small.*
- The fetched set is `test-skewed` (allocation.rs:466), the test set with a changed asset pack, UI grace and control
  (content/sets/test-skewed.jsonnet).
- Compiled, the whole set is 23,915 bytes on disk (`du -sb ~/scratch/mork/build/b8ca6aa15f26/content/test-skewed`),
  and the payload is the part of it a server sends.
- So the threshold "≥ payload / 4" is at most about 6 KB, and `serving_content`'s "≥ payload / 2" at most about
  12 KB.

*Each join opens a new client endpoint, and that endpoint holds one large block.*
- core/src/net/client.rs:248 calls `open_endpoint`, which calls `socket::open` (socket.rs:93,
  `Endpoint::new_with_abstract_socket`).
- quinn 0.11.12 allocates the endpoint's `recv_buf` as one block (endpoint.rs:754-759), sized
  `min(max_udp_payload, 64 KiB) × max_receive_segments × BATCH_SIZE`:
  - `max_udp_payload` defaults to 1,472 (quinn-proto config/mod.rs:60);
  - `BATCH_SIZE` is 32 on Linux (quinn-udp unix.rs:806);
  - `max_receive_segments` is 64 when the kernel accepts `UDP_GRO`, and 1 otherwise (unix.rs:1010-1028). The
    counting and conditioning sockets pass it through (counters.rs:116, conditioner.rs:172).
- That is 3,014,656 bytes in one block with GRO, and 47,104 bytes without.

*What follows.*
- **The control can't read 0.** At Connected, every join's own endpoint holds a live block far above 6 KB, both the
  fetched join and the cached control. A threshold "above every transport buffer" would be above 3 MB, which a
  24 KB payload never reaches. The two conditions in the design contradict each other.
- **The transport's buffer size depends on the host.** Whether the kernel takes GRO decides whether that block is
  3 MB or 47 KB. That is a new host dependence inside the proxy meant to remove one.
- **It explains the CI failure.** Run 48548226154's fetched-join reading, +3,060,066 bytes, is one `recv_buf`
  (3,014,656) plus about 45 KB. A previous join's endpoint hadn't been dropped yet. The design's diagnosis ("quinn
  frees … after a drain timer") is right, but the cause is a whole endpoint per join, and that bears directly on the
  proxy.
- **"The payload and its parse"** (allocation.rs:480 row): the parse is many small blocks, which a large-block count
  never sees.
- **`serving_content`'s claim that "a round still draining holds at most its own 4"** is unsupported. Each draining
  connection holds several blocks above 12 KB: rustls record buffers, quinn's send buffer of up to GSO segments ×
  MTU, and stream assemblers.

**Fix.** Assert the property where its free is ordered, not on the process heap:
- **(a)** If the content stage's load and its free run synchronously on one thread, assert the thread's own live
  bytes around that call. `THREAD_LIVE_BYTES` already exists (test-support/src/lib.rs:127, :135). That is the **K**
  shape the design already accepts for interest.rs and actor_table.rs.
- **(b)** Otherwise, expose a structural figure from the client, such as the content stage's scratch capacity after
  the load and the cache's held bytes, and assert that it returns to its cached-join value.
- **(c)** Make both network-heap tests `report` lines and `world` figures, as the design already does for the steady
  floor.

Drop the size-keyed counter unless a test is found that it actually separates. Fix the Harvest learning to name the
per-join endpoint.

---

## Should

### 2. Phases have no time bound, so the runaway moves into `world::crowd`

**Where:**
- DESIGN "How a feature adds a test or a measure" ("less code than a new test: no setup, no waits, no ledger entry");
- `support::world`, Time targets;
- PLAN 5.

**Evidence.**
- The design makes a phase the cheap path, and a new server test cost a ledger line. That is the right incentive, but
  every phase lands in `world::crowd`, an eight-client serial test in debug. It is already the suite's longest test by
  construction: it absorbs about 43 CI-seconds of five tests (13.8 + 11.7 + 10.7 + 5 + 2).
- Nothing bounds it after step 5:
  - the time target is set once, from the prototype;
  - nextest allows 300 s;
  - `suite-times` only shows it;
  - the 105 s hold catches it only when the whole undrawn span overflows.
- Twenty features from now, crowd is pass 1's 12 s-plus monolith again (R1-1), reached by accretion. That is the
  owner's worry, moved from test count to test length.

**Fix.**
- Each phase `report`s its own duration (`phase.<name>.seconds`), and `suite-times` prints crowd's and viewer's
  phases.
- The prototype's target becomes a gate on CI for those two tests, for example at 1.5 × the median of main's last 5
  runs.
- State the split rule: a phase that would take the test past its target goes into a sibling `world::*` test with
  the same setup and another parameter set, and that sibling is a ledger line. The shared setup stays one; only the
  serial chain is cut.

### 3. The ledger as described breaks the bundled `world-test`, and its seed is busywork

**Where:** DESIGN "The ledger of server tests"; PLAN 3.

**Evidence.**
- **It would read the ledger from the source tree.** It says `start_server*` "read … and panic if the name isn't in
  the ledger", with `server/tests/servers.txt` as a source path. But the release `world` test binary is copied into
  the bundle (scripts/build.sh:146, :269-271) and run on the reference machine, which holds no checkout
  (scripts/world.sh:37, D-RU5OXNOXJ2EKDEIZ). A runtime read of server/tests/servers.txt there fails, and every
  `start_server` panics. That takes down `scenario::world`, `trial-players` (`players_limit`) and the `world` run.
- **Its keys collide across binaries.** The thread name libtest gives is the test path without its binary
  (`dig::eight_players_…`). server/tests has 12 files compiled into several binaries, so the same name in two
  binaries collides.
- **The seed invents reasons.** The ledger starts with about 90 entries (97 `#[test]`s, rg-counted), each to carry "a
  one-line reason why no phase could hold it". Written in bulk, those reasons are invented after the fact, and they
  teach readers that the column is boilerplate. The column is the part the owner's worry depends on.

**Fix.**
- Compile the ledger in (`include_str!` from support, so the bundle carries it; cargo rebuilds on change).
- Key entries `<CARGO_CRATE_NAME>::<test path>`. `env!("CARGO_CRATE_NAME")` inside `mod support` is the test
  binary's name.
- Seed today's tests under a "before 2026-12-10, not judged" heading without reasons, and require a reason only on
  entries added after it. The unit review then judges just the new lines.
- Say that `#[ignore]` tests run by world.sh and trial.sh are in the ledger too.

### 4. `Wall` and the scoped `rg` still miss the product's own wall statistics (R1-6 partly resolved)

**Where:** DESIGN "The rule for wall time in test code".

**Evidence.**
- `Wall` covers Durations that support's helpers return, and `rg` covers raw clock reads. Neither covers wall figures
  the product reports, all of them Durations or rates read through `stats()`:
  - `ServerStats.busy_wall`, `lateness` and `uptime` (server/src/stats.rs:40-46, :121);
  - `Traffic.age`, and `sent_kbit_per_s_since`, which divides by it (core/src/net/server.rs:117-125).
- link.rs:81-82 is exactly this shape: `last.lateness.percentile(0.5) < tick_period()`. It has no clock token and no
  helper Duration. The inventory removes that line, but the next agent can write it again, and neither guard would
  object.
- The "explicit list of src files with `#[cfg(test)]` modules" also misses any src test module added later.

**Fix.**
- Add the wall fields (`busy_wall`, `lateness`, `uptime`, `.age`, `kbit_per_s`) to the check's patterns in test
  scope, under the same markers. Or give them a `Wall`-typed accessor in the stats used by tests.
- Scan every `*.rs` under src from its `#[cfg(test)]` line on, not a list.

### 5. The rate ceilings' "load can only lower them" doesn't hold at 20 ms, and they contradict criterion 2 (R1-5 partly resolved)

**Where:** DESIGN "When a rate ceiling stays in the suite"; the **K** `ceiling` rows; STATE criterion 2.

**Evidence.**

*The pacer catches up after a stall.*
- The pacer forgets quiet time only when nothing waits: `pacer.rest` is called under `if !paying`
  (server/src/session.rs:293-297).
- A session task starved while answers wait comes back with `due` in the past, and delivers back to back until it
  catches up. pacer.rs:147's test covers only the idle case.
- Separately, quinn's driver task can flush a backlog that the paced writes left in its send buffers in one go.

*The burst windows are short.*
- The burst peak is sampled on 20 ms windows (world.rs:55 `SAMPLE_EVERY`) against 8,000 kbit/s (world.rs:52) through
  `sent_kbit_per_s_since`.
- A 100 ms stall followed by catch-up can put several windows' bytes into one. Load can raise these peaks.
- No burst failure is in STATE Notes, so this is a risk, not an observed flake.

*Criterion 2 forbids them.*
- STATE criterion 2 says "rg finds no wall-clock assertion left in the suite outside its process guards", and the
  owner's direction is that wall-clock bounds leave the correctness suite.
- Keeping `ceiling` assertions is a deliberate exception that neither the criterion nor the owner questions name.

**Fix.**
- Judge the in-suite ceiling over a span where the catch-up is absorbed (bytes over a whole phase's elapsed time,
  against the steady or burst rate), and leave the 20 ms peak to `world`'s measure mode. Alternatively, count the
  pacer's own charges against its rate.
- Either way, put "rate ceilings stay as the one wall bound in the suite" to the owner (see 12), and reword
  criterion 2 to match.

### 6. "3 × the worst debug figure" probably tightens the CPU limits about 25-fold (R1-10 partly resolved)

**Where:** DESIGN tick split; owner question 4; PLAN 4a.

**Evidence.**
- Today's debug tick limit is the tick period, 33.3 ms (support/mod.rs:1050-1052).
- The CI logs already print the figures. `tick busy [thread cpu]` p99 across test-shape-ci-48535547901,
  48542600823 and 48545518480 and test-shape-suite.log has a worst of 424-427 µs (rg over the scratchpad logs).
  Generation work p99 is about 130 µs.
- Applied per call site, 3 × worst is about 1.3 ms, a limit 25 times tighter than today's. That brings back
  sensitivity to SMT, frequency and steal, which R1-10 warned about, in the opposite direction from this slice.
- The design doesn't say whether the limit is per call site or one global. Question 4 asks the owner to accept a rule
  without its numbers, although the numbers are in the logs.

**Fix.**
- State the limits never go below today's: `max(today, 3 × worst)`.
- Say per site or global.
- Put the actual worst figures (desk test included) into question 4 now.

### 7. The measured run's cadence has no trigger and no ceiling (R1-4 partly resolved)

**Where:** DESIGN "The measured run", When.

**Evidence.**
- "The lead starts `scenarios` whenever the lock is free and a runtime commit landed", plus "at least one run a
  night". At this drive's rate of 27 merges a day, most of them runtime, "whenever free" means back to back all day.
- Each run is a release bundle build on deb15, beside three agents' builds, then a quiet-wait of up to an hour and
  about 4+ minutes on rob1. rob1 is shared with other projects (D-4DCUEZRCVRYPM5K4, Why), and slice/limits' trials
  and units' deploys queue behind it.
- The nightly floor has no runner when no drive session is up. "The lead" is an agent in a session, not a timer.
- The bisect multiplies this: each midpoint is another bundle and another wait.

**Fix.**
- One scheduled run a day on main's head (a timer on deb15, or the drive's first act of the day), plus on demand: a
  unit claiming a performance effect, or the lead after a merge it judges risky.
- Cap it at N a day.
- Make the cadence an owner question, since it spends the owner's reference machine.

### 8. The regression rule on 5 samples will flag noise, and each flag costs a bisect (R1-11 partly resolved)

**Where:** DESIGN "Comparing".

**Evidence.**
- With 5 runs, the median absolute deviation is unstable, and it is 0 whenever three of five values are equal. That
  is the normal case for counts (`load_overruns`, `missed_ticks`, sessions) and for histogram-bucketed percentiles.
- At 0 the rule falls back to the fixed share, and 5 % of 0 is 0, so any count above its usual 0 is "regressed".
- With about 20 figures a run and thresholds near 2σ, a run with at least one false flag is likely. Each flag means a
  backlog item and a bisect of release builds.
- The design also doesn't say that a flagged figure is filed once. Against a fixed anchor, the same figure flags on
  every later run until the anchor moves.

**Fix.**
- Before filing or bisecting, run `scenarios` again on the same commit. A regression is one that holds in both runs.
- Use the fixed shares alone until at least 10 runs exist. Give counts an absolute allowance (for example
  `missed_ticks` ≤ 1).
- File once per figure while it stays flagged.

### 9. Between steps 5 and 6 the release-only bounds are gone, despite "no budget goes unguarded"

**Where:** PLAN 4a, 5 and "Risk to the suite budget" ("the release limits stay asserted in the release `world.sh`
from 4a until step 6").

**Evidence.**
- 4a keeps the wall half under `cfg!(not(debug_assertions))` in the existing tests: the 8 ms tick p99, the four
  remesh frames, the pump's release p99 and `JOIN_LIMIT`.
- Step 5 deletes the seven tests that carry them (DESIGN world.rs table, "merged"). Until step 6, `world.sh` holds
  none of them.
- Even before step 5, the release `world.sh` runs only when someone deploys `world`, so "asserted" means asserted if
  run.

**Fix.** Either `world::crowd` and `world::viewer` carry the same `cfg!(not(debug_assertions))` asserts until step 6,
or step 5 merges only after step 6's `judge` exists. Reword the claim to say the release bounds hold when `world` is
deployed.

### 10. The draft decision's refs won't resolve when step 1 records it

**Where:** Draft decision, `refs`; PLAN step 1 ("the lead records the decision and its four amendments on main").

**Evidence.**
- dev-proc's `check` "verifies every ref still resolves" (dev-proc SKILL.md:66).
- These refs don't exist until steps 2-6:
  - `server/tests/support/mod.rs#HANG_GUARD` and `#Wall`;
  - `server/tests/support/world.rs` and `server/tests/servers.txt`;
  - `scripts/scenarios.sh` and `tools/harness/src/scenarios.rs`.
- Recording at step 1 fails `check` on main.

**Fix.** Record at step 1 with refs that resolve today (scripts/check.sh, tools/harness/trials.json,
.config/nextest.toml, ci.yml, AGENTS.md, `support/mod.rs#STEP_LIMIT`). Each step adds its refs as its code lands, and
step 7 checks the full set.

### 11. A missing amendment: D-NQZOY45L24TQMRQ7 decides "no net growth on the network runtime"

**Where:** Draft decision, "Amends", and "It supersedes nothing and touches no cornerstone".

**Evidence.**
- D-NQZOY45L24TQMRQ7 (structural) says in its Decision: "The counting-allocator test asserts … no net growth on the
  network runtime". The design turns exactly that assertion into a `report` and a `world` figure (allocation.rs:311
  row, **R**).
- D-CBCY4M2MH23FPM7A's Decision likewise says "A counting-allocator test holds steady play to no heap growth", and
  the amendment to it doesn't touch that sentence.
- The cornerstone D-PSG42SGCEEZ762OS isn't contradicted. Its third-party allocation is "a named, measured exception",
  and a `world` figure is a measurement. But its Consequences point at D-NQZOY45L24TQMRQ7's assertions, so the chain
  should read true.

**Fix.**
- Add a fifth amendment, to D-NQZOY45L24TQMRQ7: the sim and generation threads are held to no allocation, the seat
  reuse to none, and the network runtime's live bytes are a `world` figure compared run to run, because no event
  orders quinn's frees.
- Extend the D-CBCY4M2MH23FPM7A amendment to the allocator sentence.

### 12. Two owner calls are missing; one question lacks its numbers

**Where:** DESIGN "Open questions for the owner".

**Evidence.**
- The five questions are well posed, and each gives a recommendation and a reason. But:
  - the measured run's cadence spends the owner's shared reference machine and isn't asked (see 7);
  - keeping rate ceilings as wall bounds in the suite departs from the owner's stated direction and from criterion 2,
    and isn't asked (see 5);
  - question 4 asks for a rule without the figures (see 6).

**Fix.** Add two questions, each with a recommendation:
- the cadence, recommending one scheduled run a day plus on demand;
- the ceilings, recommending ceilings over whole phases kept, with criterion 2 reworded.

Give question 4 its numbers. Seven questions on one sheet is still fine.

---

## Nit

13. **The product timers are raised to the guard's own value.** DESIGN "Product timers" and PLAN 2 raise
    `join_patience_ms` and `idle_timeout_ms` to 60 s, which is exactly `HANG_GUARD`. A wait on a session's end that
    the timer decides then lands on the guard. I found no such test today (losses end by close,
    L-DWIWCXT426VUQH5J), but use 30 s.
    - Apply it in `start_server_on`, before the test's own `change`, so cache.rs:379's patience test keeps its value.
14. **link.rs:62's new proxy duplicates link.rs:55-57.** Those lines already hold the link's bytes over ticks between
    the tick payload and `TICK_WIRE_BYTES_LIMIT`. Make the rate line **R**, not a new **P**.
15. **"Phases return checks" doesn't survive a wait.** support's waits panic at `HANG_GUARD` and on `expect`, and the
    panic hook aborts. A phase that hangs still hides every later phase. Say so beside D-LBWFFPODJ6TRMWGB.
16. **`HANG_GUARD`'s progress needs a progress argument on every wait.** `pump_until` and `wait_for` take only a
    predicate. Printing "chunks meshed of the total" means a new argument or a `Progress` trait across their callers,
    which step 2 should size.
17. **`scenarios` bundles a drawn run with an undrawn one.** bundle-run.sh's `measurements` and `drawn` lists are per
    run (bundle-run.sh:19-25). With `frame-unsynced` and `ui-screen` inside it, `scenarios` is drawn, and a software
    render env makes the whole run non-measuring, including `world`. List it as drawn and say so, or run `world` on
    its own.
18. **"Join to playable" is one sample per run.** The viewer joins once. Say that this figure is judged against its
    budget but not compared for regression, or take several joins.
19. **The suite-times lines are copied into the drive log at every merge.** That is 27 copies a day of something the
    CI job summary already keeps. Point the overarching review at the CI summaries instead (see "Over-engineering").

---

## The first review's findings

| R1 | Rank | Status | Note |
|---|---|---|---|
| 1 | Must | Resolved | The split into crowd at 40 × 24 and one full viewer, per-client figures from the viewer, and the target from a prototype answer it. The new risk is 2. |
| 2 | Must | Resolved | The welcome carries the lead: protocol.rs:1137-1142, `Event::Connected` client.rs:390, view state.rs:1392, from content session.rs:214. Test content has 15 (compiled `test` server.json). The pilot refuses only past `tick + lead` (sim.rs:894-902), and `last_server_tick + 14` can't pass it. The queue holds lead + 2 (sim.rs:359). The margin is stated. |
| 3 | Must | **Not resolved** | The counter can be built (Layout on alloc, dealloc and realloc, test-support/src/lib.rs:140-176; one relaxed load a call), but its threshold can't exist. See 1. |
| 4 | Must | Partly | Coalesced on main, runtime commits only, bisect, backlog ownership and the D-N7G7 amendment are right. The trigger and rate aren't settled (7), and false flags drive bisects (8). |
| 5 | Should | Partly | The ceilings are kept as asked, but the pacer argument fails at 20 ms, and criterion 2 isn't reconciled (5). |
| 6 | Should | Partly | `Wall` can be built (private field, accessible to `support::world` as a child module). The product's wall stats leak (4). |
| 7 | Should | Resolved | All rows added. Nit 13 on the timer value. |
| 8 | Should | Resolved | 300 ticks from chunk edges; the accounting identity; the viewer keeps the six-chunk walk. |
| 9 | Should | Resolved | The merged/kept column, the roof kept, gather before build, parameters, checks returned. Nit 15. |
| 10 | Should | Partly | The 3 × rule is ambiguous, probably tightens, and its numbers are left out (6). |
| 11 | Should | Partly | Median of 5 and an anchor are right; MAD on 5 is degenerate (8). |
| 12 | Should | Resolved | 105 s kept; test-seconds against main's median of 5. |
| 13 | Should | Partly | The mechanism is sound; reading it at run time breaks the bundle, and the seed is busywork (3). |
| 14 | Should | Partly | `read_if` added, and three amendments added and right. D-NQZOY's amendment is missing (11), and the refs fail at step 1 (10). |
| 15 | Should | Resolved | The allowlist, 4a-4c, the order, criterion 5 as a question, limits untouched. The new gap is 9. |
| 16 | Should | Resolved | Progress, the 300 s override, priority revisited. Nit 16. |
| 17 | Should | Resolved | `players_limit` kept. |
| 18 | Should | Resolved | Said plainly; filed as backlog. |
| 19 | Nit | Resolved | |
| 20 | Nit | Resolved | Seven tests, about 55 s, listed. |
| 21 | Nit | Resolved | `connections`, stats.rs:123. |
| 22 | Nit | Resolved | |
| 23 | Nit | Resolved | The dert shelf is recommended, and the push-rule exception is named. |
| 24 | Nit | Resolved | Named as new if none exists. |
| 25 | Nit | Resolved | |

In all: 14 resolved, 10 partly, 1 not.

## On the brief's specific checks

**The ledger with capi and nextest.**
- Under nextest each test is its own process, and libtest still runs it on a thread named for the test, so the name
  read works. It does under `world.sh --test-threads 1` too.
- No server/tests code starts a client or server off the test thread. The only spawns are `ask_together`,
  `edit_together` and the allocator's control thread, and none of them start one.
- Leaving capi to step 3 is fine.
- The real interactions are the bundle and the name collisions (3).

**The 300 s override against the 60 s guard.**
- The two are consistent: a wait gives up at 60 s, and a test that keeps making progress is killed at 300 s.
- CI's 105 s hold fails long before 300 s matters there, so the override matters only on a loaded deb15.
- The risk is 2, not the numbers.

**3 × the worst CPU figure.** See 6.

**MAD on few samples.** See 8.

**The per-step plan keeping main green.**
- Each step gates on a dispatched CI run, steps 2-4 only remove waits, and the allowlist lets step 2 land.
- Breakages to watch:
  - the ledger's file read in a bundle (3);
  - the release bound gap (9);
  - step 1's refs (10);
  - the timers applied after `change` (13).

## Over-engineering

For one owner and a handful of agents, these can go without losing the purpose:
- **The MAD term.** Use fixed shares and a confirming rerun (8). This is simpler and catches more true regressions per
  hour of rob1.
- **"Whenever the lock is free".** Use one daily run plus on demand (7).
- **The drive log's per-merge growth lines and the "measured/pending" range bookkeeping.** The CI job summary and the
  results store's last recorded commit against main's head carry the same facts, and the overarching review can read
  those.
- **The bulk reasons in the ledger seed.** Grandfather the existing tests (3).
- **The size-keyed allocator counter.** It answers nothing as specified (1).
- **The median of main's last 5 junit for test-seconds.** This can be kept, but it is the noisiest output and the
  105 s hold already gates time. The test list diff, the slowest tests and the crowd/viewer phase times are what show
  growth.

Keep: `Wall`, the ledger, the wall check and its allowlist, the crowd/viewer split, `scenarios judge|record` with an
anchor.

## The draft decision

- **Form.**
  - It is in dev-proc form: `status: proposed`, `importance`, `read_if` (three good cues) and `refs`.
  - Context, Decision, Why and Consequences carry why and cues, not commands.
  - The Decision's first bullet is a fair, durable statement of the rule.
- **Amendments.**
  - D-4DCU: right, and conditional on question 2.
  - D-CBCY: right as far as it goes. It is missing the allocator sentence (11).
  - D-RST3: right.
  - D-N7G7: right.
  - D-NQZOY45L24TQMRQ7: missing (11).
- **Refs.** Several fail at step 1 (10).
- **Cornerstones.** No conflict:
  - D-PSG42's measured third-party exception;
  - D-276Z5EFVMZJ73CIW, used correctly for simulated-time proxies;
  - D-B55FU43Y54ZJ5EEM, which the "one full client beside the server" argument relies on.

## Owner questions

They are few, well posed, have a recommendation first, and give reasons. Add the cadence and the ceilings questions,
and put the figures into question 4 (12).

## Verdict

**Another pass, a short one.**
- Must 1 needs a different proxy for the two network-heap tests. Options (a) to (c) in its fix are cheap, and (c)
  alone is acceptable.
- Shoulds 2, 3, 5, 6, 10 and 11 are edits to the design text and the draft decision.
- 7, 8, 9 and 12 are a paragraph each.

After that, it is ready for the owner.

Counts: 1 Must, 11 Should, 7 Nit.
