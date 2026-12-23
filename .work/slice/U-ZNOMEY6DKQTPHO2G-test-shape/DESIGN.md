# Design

Pass 4. Pass 1 (5bb914d8) was reviewed in review-design-1.md: 4 Must, 14 Should, 7 Nit; pass 2 answered it. Pass 2 was reviewed in review-design-2.md; pass 3 answered it. Each finding is answered where it lands, marked like "(R1-1)", and the tables at the end list them all. Pass 4 folds in an independent check of the owner sheet's recommendations; its changes are marked "(C4)" and listed in "Pass 4" at the end.

## Problem

The suite does three jobs at once:
- it is the correctness gate;
- it is a performance gate, through wall-clock bounds in its server tests;
- it is where every unit proves itself, by adding a test.

Each job distorts the other two.

**Wall-clock bounds fail on loaded hosts and pass without proving anything.**
- deb15 runs at load 11 to 34. There, the tick-budget and view-opening assertions fail 3 to 7 times a suite and pass alone (STATE Notes).
- On CI, `a_join_among_seven_idle_players_misses_no_tick` aborted three times in five runs of main, for example run 48538913471: SIGABRT at 25.65 s, "the view distance did not open" at server/tests/world.rs:968. That is `STEP_LIMIT`, then 20 s. The test takes 10.7 to 11.3 s on CI and 21.9 s on deb15 at load about 2, so the guard sat at about twice its normal time. fix/step-limit (40fd45d2) raised it to 60 s ahead of this slice.
- allocation.rs's `a_join_with_a_fetch_leaves_no_net_heap_on_the_client` failed once on main's CI (run 48548226154) on a heap total read at a moment. The fetched join read +3,060,066 bytes against cached joins of [-71, 1561, 1539, 1511, 25], and the same code passed an hour before.
- A pass on either host says nothing about the reference machine, where the budgets are judged (D-CBCY4M2MH23FPM7A, D-RU5OXNOXJ2EKDEIZ).

**The suite grows by accretion.**
- Since 2026-12-01, test code gained 19,203 lines and lost 4,777 (`git log --numstat` over server/tests, core/tests, capi/tests, tools/*/tests, the client's test sources and scripts/*test*).
- server/tests/world.rs has 72 functions in 1,976 lines. Its 25 suite tests take 138.9 of the suite's 267.1 test-seconds (52 %; this design's deb15 run).
- Five eight-player tests start their own server and eight clients each:
  - `eight_walking_players_hold_the_tick_budget_and_the_steady_rate`
  - `eight_players_opening_their_view_distances_at_once_keep_the_tick_rate`
  - `a_join_among_seven_idle_players_misses_no_tick`
  - `eight_players_join_within_the_budget_as_strangers_and_as_known_players`
  - `dig::eight_players_building_at_every_tick_hold_the_tick_budget`
- The drawn side has the same pattern: CI's Scenarios step runs ten visits, one per feature (ci.yml:108-121), and bundle-run.sh names 21 runs.

**The suite sits near its limits.**
- On CI, the undrawn steps take 77 to 80 s of their 105 s hold, and the whole suite takes 119 to 122 s, printed beside the build host's 120 s budget (runs 48545518480, 48542600823 and 48535547901; R1-19).
- On deb15, the Rust step's tail is the slowest world test: the `rust tests` step takes 38 s, of which `a_join_among_seven_…` is 21.9 s.

The owner's concern (chat, 2026-12-10) is that a rule alone won't hold, because adding a test per feature is the easy thing. The design has to make extending a shared scenario the cheaper path, and has to make skipping it visible mechanically.

## Approach

1. **The suite asserts what does not depend on the host's speed, and names its exceptions:**
   - counts read after an event the code emits;
   - outcomes in simulated time;
   - lower bounds on a timer the code owns, which load only makes safer (a patience; marked `guard`).

   The pacer check (owner question 7, "Rate ceilings leave the suite") is not among these: it is a timing-based smoke check, named as such (C4b).

   Every other wall read is either a hang guard or a printed figure. Some kept checks are not host-independent, and the design says so rather than calling them deterministic (C4). They are empirical margins, kept because they have not flaked, and each moves to **M** if it does:
   - **thread CPU against coarse debug limits** (owner question 4): CPU time still depends on the host's speed, SMT and frequency; the limits are generous guards, not portable guarantees;
   - **the pushed-back client's input margin** of 14 ticks (world.rs row): a loopback delay past it fails the test;
   - **proxies that may still flake**: `stalled_walking` and the build accounting's denial set;
   - **CI's time gates**, the 105 s hold and crowd's and viewer's targets, which are CI's runner time by nature; they sit in CI's summary, not in a test's assertion.

   With owner question 7's recommended answer, no rate ceiling stays in the suite (C4); its other option keeps whole-phase ceilings as one more named empirical exception. Durations that helpers return, and the product's own wall statistics, are a type that can't be compared, so the compiler refuses an assertion on them, and a check refuses raw clock reads in every test (R1-6, R2-4).
2. **Performance is judged in measured scenarios on the reference machine.** `world` (the server, headless players and one full-view viewer) and `frame` (the drawn client) are run by one command, judged against the budgets, recorded, and compared with a rolling baseline. They run once a day on main's head and on demand, capped, not per merge (R2-7). A regression is bisected over the commits in its range and owned by a performance backlog item (R1-4).
3. **The suite shares setup.** `support::world` is the eight-player setup, written once, behind two suite tests (`world::crowd`, `world::viewer`) and the measured scenario. A feature adds a phase or a step, which gives it a check and a figure from the same lines. Each phase reports its own seconds, and the two tests hold a time target on CI, so the runaway can't move into one long test (R2-2).
4. **Growth is held mechanically.**
   - A ledger, compiled into the tests, lists every test that starts a server or a scripted client, and support's start functions refuse a test missing from it. A new one shows in the merge diff with its reason (R1-13, R2-3).
   - Each merge also shows the slowest tests, the phases' times and the tests added and removed.
   - CI keeps its 105 s hold as the aggregate gate on the non-drawn suite's time; crowd's and viewer's targets gate those two tests alone (R1-12, C4).

## The rule for wall time in test code

- **`HANG_GUARD`**: 60 s for one wait.
  - fix/step-limit already set `STEP_LIMIT` to that value; step 2 renames it and applies it to the other guards.
  - The panic prints what was waited for, its progress (for example chunks meshed of the total) and how long ago that last changed, so a hang tells apart from slowness (R1-16).
  - Progress needs a value from the caller: `pump_until` and `wait_for` take only a predicate today. Step 2 adds a second form, `pump_until_with(progress, done)`, where `progress` returns a `(done, of)` pair. The existing form stays and prints no progress, so only the long waits (meshing, joining, walking) are moved. Step 2 counts the call sites it moves (R2-16).
  - nextest's `terminate-after` stays the process guard: 120 s a test, and 300 s for the `world` tests through their own override.
- **`Wall`**, a newtype for every Duration a helper measures (`join`, `enter`, `pump_until`, `stand_until`, `frames_until` and the rest; support/mod.rs:759-843).
  - It has `Display` and `report(name)`. It has no `PartialOrd`, no `Deref` and no `Into<Duration>`.
  - Comparing it fails to compile, so walk.rs:172's `acknowledged < Duration::from_secs(5)` can't be written again (R1-6).
  - **The product's wall statistics** are the same shape, with no clock token (R2-4): `ServerStats.busy_wall`, `lateness` and `uptime` (server/src/stats.rs:40-46, :121), `Traffic.age` and `sent_kbit_per_s_since`, which divides by it (core/src/net/server.rs:117-125). link.rs:82's `lateness.percentile(0.5) < tick_period()` is one. The check below names these fields as patterns too, under the same markers, so a new comparison on them needs a marker the reviewer sees.
- **`report(name, value, unit)`** prints a `figure <name> <value> <unit>` line and asserts nothing.
- **The check** (scripts/check.sh). `rg` for raw clock reads (`Instant::now`, `.elapsed()`, `SystemTime`, `thread::sleep`, `tokio::time::{sleep,timeout,Instant}`, and in C `now_ms` and `sleep_ms`) and for the wall statistics above (`busy_wall`, `lateness`, `uptime`, `.age`, `kbit_per_s`). It is scoped to:
  - the `tests/` directories, `*/tests.rs` and the C test sources (`client/src/*_test*.c`, `ui_test_main.c`);
  - every `*.rs` under a `src/`, from its first `#[cfg(test)]` line on, so a test module added later is covered without a list (R2-4).

  Each hit must be in support's helpers or on a line marked `// wall: guard`, `pace`, `synthetic` or `count` (in C, `/* wall: guard */`, `pace` or `report`):

  | Marker | What it marks |
  |---|---|
  | `guard` | a wait limit, or a lower bound on a timer the code owns (a timer never fires early), with its margin named where load could close it; the pacer smoke check's derived bound, if step 4a derives one, and no empirical slack (C4b) |
  | `pace` | a sleep that only spaces frames or ticks and decides no outcome |
  | `synthetic` | an `Instant::now()` used only as the origin of synthetic instants |
  | `count` | a count no clock decides, read after the event that ends it: a wall statistic's samples (link.rs's `busy_wall.count() == ticks`), or events of a stepped run (sim.rs's `load_overruns`, the loads the sim waited for) |
  | `report` | C only, which has no `Wall`: a reading that is only printed |
  | `measure` | from step 5: a reading of a measurement, which judges on the reference machine and asserts nothing in the suite: `players_limit`'s nine lines (as comments, the trial's code unchanged; from step 5 its process CPU is read under world.rs's counting allocator, which costs each allocation a few atomics) and `scenario::world`'s figures |

  The owner chose pacer-check for question 7, so there is no `ceiling`, and the `measure` marker for `players_limit` (drive-calls/2026-12-10-test-shape-markers), which step 5 adds to the check and uses for its own measured scenario. Support's printed `tick_busy` takes whichever of `measure` or a helper's exemption step 5 finds fits.

  Until steps 4 and 5 remove them, the known outcome-deciding windows are listed in `.config/wall-windows.txt`, which the check accepts. Criterion 2 includes that list being empty (R1-15).

### Rate ceilings leave the suite; a timing smoke check of the pacer (R1-5, R2-5, C4, C4b)

Pass 3 kept the stream-rate ceilings in the suite, judged over a whole phase, on the claim that over a phase load can only lower the rate. The check of the sheet (C4) showed that claim does not follow from the code, and pass 3's account of a catch-up was wrong too:
- **No catch-up burst from the pacer.** `charge` sets `due = due.max(now) + time` (server/src/pacer.rs:47-49), so a session task starved while answers wait does not bank the idle time; its unit test checks exactly that (pacer.rs:92-95). Pass 3's "sends back to back until it has caught up" is withdrawn.
- **But bytes over a phase are not bounded by rate × elapsed.** An answer is charged after it is sent, at its size, so a finite interval can hold an answer whose charged time runs past the interval's end (pacer.rs:46-49). An answer due within the timer's grain goes at once (pacer.rs:34-39). `observe` trues the charges up against the wire later, and can pull `due` back while the wire lags the charge (pacer.rs:52-65). The tick datagrams go out before the pacer is consulted (server/src/session.rs:287-291) and are paid for only when `observe` trues up, or forgotten by `rest` when nothing waited (:293-297). And a phase boundary drains nothing: bytes charged before a phase starts can reach the wire inside it, as quinn's driver flushes its send buffers when it runs.
- The existing low-rate test already allows for whole-answer overshoot with 50 % headroom on its windows (server/tests/world.rs:519-523).

So a whole-phase ceiling is an empirical bound with residual host sensitivity, not an invariant. The recommended answer to owner question 7 (option pacer-check) is:
- **In the suite, a timing-based integration smoke check of the pacer** (C4b). `a_low_stream_rate_holds_…` asserts that its stream took at least as long as the pacer's spacing allows. What it is and is not:
  - **Not a proof.** It shows, on the conditions tested, that answers were spaced. It does not prove every answer goes through the pacer on every host: scheduler, generation or transport delay can stretch an unpaced stream past the bound, so load that makes the check safe from false failures also weakens what it can catch. Step 4a's mutation with the pacer bypassed is evidence on the host it ran on, not a host-independent guarantee. The decision makes no claim about it.
  - **Matched events.** The interval must hold every answer it counts. Today the clock starts after all the wants are sent (server/tests/world.rs:501-505), so a preempted test can have answers served before it starts. The check starts its clock and reads the server's served-bytes count before the first want, and ends at the last answer's arrival (every chunk resident), reading the count again; only bytes between those two reads count.
  - **A derived bound, not slack.** For the n answers in the interval, the pacer cannot have sent the last before start + Σ time_of(bytes_i) over the first n − 1, less: the timer's grain (answers due within 1 ms go at once, pacer.rs:37-39; the grain does not accumulate, since each charge runs from `due`); the charge's rounding (`time_of` truncates to whole microseconds, at most 1 µs an answer, pacer.rs:41-44); and the wire correction's pull (`observe` moves `due` back by what the wire has yet to carry of the charges, pacer.rs:61-65, at most the bytes charged but not yet on the wire, which step 4a bounds from the transport's send window). Positive corrections (headers, ticks) only lengthen the stream. Step 4a writes the derivation into the test's doc. Step 4a found the pull needs no term: `observe` and `rest` move `due` back only once it is past, and the next `charge` runs from the time of sending when `due` is past, so a pull brings no answer forward.
  - **`elapsed > 2 × WINDOW`** is not kept by relabelling it: it was there so the 500 ms windows saw several, and they move to `world`. The stream is sized so the derived bound itself exceeds a second, and that bound replaces it. As built, the bound is computed from the bytes served, which the client's asks decide: 1.57 s paced, 0.80 s with the pacer bypassed, against a bypassed stream's 0.1 s, so it is printed rather than held to a second.
  - **Fallback.** If step 4a cannot derive a bound tight enough to fail a bypassed pacer on the build host, the check becomes a test-visible charge invariant instead, a server count of answers charged to the pacer read against the answers served after the stream ends, or the question goes back to the owner. It never gains empirical slack under the `guard` label.
- **The pacer's arithmetic** stays held by its unit tests on synthetic instants (pacer.rs:83-167), **K** `synthetic`.
- **Every wire-rate ceiling is a `world` figure (M)**, judged on the reference machine: the whole-phase steady and burst rates, the 20 ms burst peak (world.rs:55 `SAMPLE_EVERY` against 8,000 kbit/s, world.rs:52) and the low-rate stream's 500 ms windows. The six suite rows that held a whole-phase ceiling print it with `report` instead, except the edits scenario's steady rate, which task/suite-headroom dropped as nothing read it.
- Pass 1's `kbit_over_ticks` proxy stays dropped: dividing by ticks run would raise the rate on a host that misses ticks.

With that answer, criteria 1 and 2 need no rate exception; they are reworded only to name the `guard` lower bounds they already meant (owner question 7). The smoke check's bound is derived from the code, not tuned, which is what lets it sit under `guard`.

The other options:
- **keep-phase**: keep an empirical whole-phase ceiling, marked `ceiling`. It then has to state the interval's boundaries (from the first answer charged in the phase to the last byte read, not a wall phase), allowances for data outstanding at the phase's start, one answer's size, the timer's grain and the tick traffic, and it accepts residual host sensitivity; criteria 1 and 2 are reworded to name it as an exception.
- **move-all**: every ceiling goes to `world` and the suite keeps no integration check of the pacer; its unit tests hold its arithmetic alone.

A **floor** on a rate is the opposite case, because load breaks it. link.rs:62's rate line is **R**: link.rs:55-57 already hold the link's bytes per tick between the tick payload and `TICK_WIRE_BYTES_LIMIT`, so a per-tick proxy would duplicate them (R2-14).

## How a count stays deterministic: wait on an event, not on a window (R1-3)

A count is host-independent only if it is read after an event that the code emits once the counted work is done, on the thread that does it or ordered after it. Two shapes break this while looking like counts:
- **A settle window**: "settled once nothing changed for 100 ms" (allocation.rs `settled`) or "for 40 frames" (the roof's `settled_light`).
- **A read at a moment**: a shared group's live bytes, read as a stage is reached, raced by frees on other threads.

What the counting allocator can and can't give (test-support/src/lib.rs:120-136):
- It keeps per-group totals, and it charges a free to the group of the thread that frees. So a group's byte total moves with whichever thread frees, and when it frees.
- It keeps no per-block record.
- quinn 0.11 frees a connection's state in its endpoint driver after a drain timer (3 × PTO), and mork has no hook at that free. No event mork can emit orders after it.

Pass 2 proposed a size-keyed count of live blocks above a threshold. Review 2 showed no threshold can work (R2-1): each join opens a quinn endpoint (core/src/net/client.rs:248 → quinn's socket.rs:93) whose receive buffer is one block of 1,472 bytes × 64 GRO segments × a batch of 32 = 3,014,656 bytes when the kernel accepts `UDP_GRO`, and 47,104 bytes without it. The test's payload is about 24 KB. So the transport's own block is both larger and smaller than the payload depending on the host, and that block, freed whenever quinn's driver drops the endpoint, is also what failed CI run 48548226154: the fetched join grew `ClientNetwork` by 3,060,066 bytes, one endpoint buffer plus change, against cached joins of −71 to 1,561. The size-keyed count is dropped.

What the code does order is the free itself. The fetch stage (core/src/net/client.rs:315-349) parses the payload (`SharedContent::from_payload`, :327), verifies it, places it in the cache (:332), drops the parse at the end of the match and empties the scratch (`*scratch = Vec::new()`, :347), all with no `.await` between :326 and :348. On the multi-thread runtime (capi/src/state.rs:694) a task moves between threads only at an `.await`, so that section runs on one thread from start to end. Only the scratch's growth, in `read_frame_if` (:325), may have run on another.

So the design does three things:
- **Asserts where the free is ordered, on the thread that does it.** Step 4b moves :326-347 into a synchronous function, `load_fetched(scratch, announced, cache, notes)`, with no change in behaviour, and tests it in a core test binary that installs the counting allocator, as core/tests/actor_table.rs does (the function is reachable there through a `#[doc(hidden)]` export, or the test sits in a src test module if the allocator can be installed there; step 4b picks), with the calling thread's own live bytes (`thread_live_bytes`, test-support/src/lib.rs:127), the way `content_calls_heap` (support/mod.rs:384) already brackets the content calls. In the test the scratch is filled on the same thread, so the assertion is exact: after the call the thread's live bytes are lower than before by at least the scratch's capacity, and `scratch.capacity() == 0`. A kept parse or a kept copy fails it on any host. A second case does the same with a payload that fails to load and one whose identity differs, since those paths drop the parse too. **K**.
- **Keeps the fetch test's events, drops its bytes.** allocation.rs:480 keeps what is ordered: the client fetched once, was Connected, and the cached joins fetched nothing. The `ClientNetwork` growth becomes a `report` line, with no bound.
- **Stops asserting the network runtime's byte totals at all.** No event orders quinn's frees, so `serving_content_…` and `steady_ticks_…`'s network floors become `report` lines and a figure in `world`'s measure mode (network live bytes at the start and end of the walk), compared run to run.

That is what can't be made host-independent, and where it goes instead. The serving side has no such section: what it sends sits in quinn's send buffers until the peer acknowledges it, and no event orders that free.

## Inventory

Fates:
- **P**: a host-independent proxy in the suite (named in the row).
- **M**: a figure in a named measured scenario, judged on the reference machine.
- **R**: removed (with the reason).
- **K**: kept as it is: a count read after an event, or a bound that load can only make safer; or one of Approach 1's named empirical exceptions (coarse thread-CPU limits, the input margin, a proxy that may flake), kept until it flakes (C4).
- **G**: a hang guard, at `HANG_GUARD` or already far above normal.

`assert_tick_budget` (support/mod.rs:1089) is split. "Tick split" in the rows means:
- `busy_cpu.count == ticks`: **K**.
- The tick's thread-CPU p99: **K** in debug against a limit that never goes below today's, `max(today, 3 × worst)`, one limit per call site (R1-10, R2-6). Today's is the tick period, 33.3 ms (support/mod.rs:1050-1052). The worst debug p99 in the logs is 424 µs (`tick busy [thread cpu]`, rg over CI runs 48535547901, 48542600823, 48545518480 and the baseline suite run), so 3 × worst is about 1.3 ms, 25 times tighter than today; the rule keeps 33.3 ms. In effect the debug limits stay where they are, and the rule only moves one that today sits below 3 × worst. The 8 ms release limit is **M** `world`.
- `load_overruns == 0` and `missed_ticks == 0`: **M** `world`. They are wall bounds by nature (D-CBCY4M2MH23FPM7A, Consequences).

### server/tests/support/mod.rs, allocation.rs, interest.rs

| Where | Assertion | What it protects | Fate |
|---|---|---|---|
| support:55 `STEP_LIMIT`, used by `pump_to`, `pump_doing` (`pump_until`, `stand_until`) and `wait_for` | panics past the limit | that a wait ends | **G**. Already 60 s on fix/step-limit (40fd45d2), ahead of the plan. Step 2 renames it `HANG_GUARD` and adds progress to its panic. |
| support `join`, `enter`, `pump_until`, `stand_until` returning Durations | none in support; callers compare them (walk.rs:172) | join time and latency | **M** `world` (the viewer's join); `Wall` type |
| support `take_input_latency`, `applied_after` | wall latency, printed | input responsiveness | **M** `world` (the viewer) |
| support:1196 test Listener idle 10 s; capi/tests/c_api.rs:377 the same | closes an idle listener | test resources | **G**: raised to `HANG_GUARD`, so a starved test can't lose its listener |
| allocation.rs:42 `WARM_UP` 4 s, :53 `SPAN` 1 s × 3, `pump_for` (:227) in `steady_ticks_…` | the counts' spans are wall time | the window the counts cover | **P**: spans counted in server ticks (120 to warm up, 3 × 30 to count) |
| same test | sim and generation allocations `(0, 0)` | static allocation (D-PSG42SGCEEZ762OS) | **K** (owned threads, bracketed by tick counts) |
| same test (:311), `play_span` (:148-187) | the network floor, the minimum of the group's live bytes sampled through a wall span, must not rise in every span | the network heap doesn't grow in steady play | **R** as an assertion: no event orders quinn's frees (R2-1). It becomes a `report` line, and **M** `world` (network live bytes over the walk, compared run to run). |
| allocation.rs `a_leave_and_a_join_that_reuse_a_seat_…` (:409, :416) | `pump_for(WARM_UP)`, two 4 s windows, as its warm-up and its "join done" (R1-7) | seat reuse allocates nothing | **P**: wait for the returning client to step (`walk_to`) and for `seats_taken` to equal the players. The zero counts stay **K**. |
| allocation.rs:473-545 `settled`, `SETTLED_FOR` 100 ms inside `SETTLE_WITHIN` 10 s | a group's live bytes count as settled once they hold still for 100 ms | the baseline for heap growth | **R**: its callers' byte assertions become `report` lines, which need no baseline window |
| allocation.rs:480 `a_join_with_a_fetch_leaves_no_net_heap_on_the_client` | growth of `ClientNetwork` live bytes from a settled baseline to the moment the stage is reached; fetched − largest cached < payload / 4 | the payload and its parse are freed before `Join` is sent | The free moves to a **K** test of the fetch stage's synchronous section on its own thread (`load_fetched`; "How a count stays deterministic"). This test keeps its events (fetched once, Connected; cached joins fetch nothing) and `report`s the byte growth. Its failure on CI run 48548226154 was one quinn endpoint's receive buffer (3,014,656 bytes with GRO), not the payload (R2-1). |
| allocation.rs `serving_content_…_grows_no_network_heap` | rounds wait for `sessions_ended_lost == ended` (an event), then `settled(Network)` (a window); floors must not grow by a payload a fetch | no payload copy kept per fetch | The network floors **R** as assertions, `report` lines and **M** `world` (no event orders quinn's frees, R2-1). Sim and generation `after == before` stay **K**. |
| allocation.rs `the_clients_pumps_allocate_nothing_…`, `a_session_ended_while_an_answer_waits_…`; interest.rs:179-199; core/tests/actor_table.rs:29, :525; core/src/world/light.rs:963-982; core/src/replica.rs:3030-3061 | a thread's own allocations or live bytes around a synchronous call, or the sim and generation groups' between two events, held to 0 or an exact count | static allocation | **K** |
| allocation.rs:69 `MESHED_WITHIN` 20 s, interest.rs:25 own `STEP_LIMIT` 30 s | waits | that a wait ends | **G** `HANG_GUARD` |
| interest.rs `walk_took` | printed | | `report` |

### server/tests/world.rs

The last column says what happens to each test: **merged** into a `world` test (and deleted), **kept** as its own test, or **measure** (becomes a phase of the measured scenario only). Nothing is deleted that a phase can't hold (R1-9).

| Test | Assertion | What it protects | Fate | Test |
|---|---|---|---|---|
| `clients_agree_on_every_chunk_after_edits_on_a_clean_link`, `…_lossy_link` (`Scenario::finish`, :230) | tick budget; `generation_work.count == jobs`; `work_p99 <= GENERATION_WORK_P99_LIMIT` (thread CPU); `peak_kbit <= BURST` on 20 ms windows; `steady <= STEADY` over 1 s | edits reach every client, and their costs | tick split; count **K**; work p99 **K** debug at `max(today, 3 × worst)`: today 100 ms, worst p99 in the logs 224 µs, so it stays 100 ms; release **M** `world` (build); the 20 ms peak **M** `world` and the burst over the whole run `report` and **M** `world` (R2-5, C4); the steady rate over a second is no longer read, as no budget or figure list used it (task/suite-headroom) | kept |
| `a_client_that_asks_faster_…`, `a_pushed_back_client_is_served_…`, `edited_chunks_are_served_through_fewer_buffers_…`, `a_client_that_leaves_while_pushed_back_frees_its_seat` | counts; waits | pushback | **K**; **G** | kept (capacities differ from `world`'s) |
| `a_pushed_back_client_s_inputs_arrive_in_time_and_its_builds_apply` (:375-415) | `inputs_late == 0` with inputs 4 ticks ahead; `inputs_refused == 0` | inputs don't queue behind chunk answers | **K** with a margin (R1-2): stamp at `lead − 1`, with the lead read from the welcome (`view().input_lead_ticks`, 15 in content/local/server.ts, as walk.rs:155 reads it), which is 14 ticks, about 470 ms. Both counts stay 0. This is a margin, not host independence: a loopback delay past 14 ticks is the starvation the test exists to catch. | kept |
| `a_full_outbox_drops_datagrams_…` | waits | digests repair | **G** | kept |
| `leaving_while_answers_wait_for_inbox_buffers_leaks_none` (:474) | a 150 ms sleep so the inbox fills | race setup | **P**: wait, unpumped, until the core's `Shared::parks_waited` rises: the count of answers that waited for an inbox buffer, kept only in test builds (`test-hooks`), since the server's `want_pushbacks` counts its own want queue full, not the client's inbox. What the test then cannot see is PLAN step 5's to settle (fix-verify S3). Step 5 settled it: the test passed every planted leak, its one reachable leak is held by core's `a_reader_aborted_while_it_runs_has_its_buffer_freed`, and the test and `parks_waited` went | deleted (step 5) |
| `a_low_stream_rate_holds_…` (:510, :520) | peak ≤ 1.5 × 300 kbit/s on 500 ms wall windows; `elapsed > 2 × WINDOW` | the content's stream rate | the peak, over the whole stream and on 500 ms windows, `report` and **M** `world` (R1-5, R2-5, C4); the suite keeps a timing-based smoke check of the pacer: the stream, between matched start and end reads, took no less than the bound derived from pacer.rs, **K** `guard`, or a charge-count invariant if no useful bound derives ("Rate ceilings leave the suite", C4b); `elapsed > 2 × WINDOW` is replaced by that bound, not relabelled | kept |
| `a_client_past_its_limit_is_refused_…` | counts | per-client limit | **K** | kept |
| `an_edit_costs_the_tick_no_more_than_its_share_of_the_budget` (:585, :601) | (busy_cpu delta − idle mean × ticks) / 64 ≤ limit / desk rate; a 2 s sleep for idle ticks | per-edit cost | **K** thread CPU at `max(today, 3 × worst)`: today 1.39 ms against 0.52 ms measured, so 1.56 ms, a little looser (D-RST3TMLDWCF77PJZ, R1-10, R2-6); the sleep becomes **P**: 60 idle ticks counted; release **M** `world` (desk) | kept |
| `a_tick_full_of_edits_to_fresh_chunks_holds_the_budget` (:635) | tick budget | the desk's cap of 24 (D-6SOY4R5SXJMLFWWL) | tick split; release **M** `world` (desk), where B-5MJ655G37MPYXPNP's figure lives | kept |
| `roof::a_roof_above_…_lights_it_again`, `roof::the_roof_is_known_on_a_lossy_link_by_its_digests` (:690, :804-815) | settled = 40 unchanged frames of 5 ms; `roof_bytes × 8 / took` ≤ burst; steady ≤ 256 over 1 s; tick budget; `column_refetches == 0`, `column_edits_applied == edits_applied` | light under a roof above the followed volume (27 chunks), which is never sent | settle **P**: settled when the client holds the server's state of every column it lights from, a mesh of every chunk, and is at rest (`Replica::is_at_rest`: no worker task, mesh, check or retry under way), as a lossy link's client applies only some edits as deltas; `roof_bytes × 8 / took` over the whole roof and the steady rate over the phase `report` and **M** `world` (C4); tick split; delivery counts reported, not judged; applied deltas no greater than edits **K** (task/roof-refetch) | kept. At 128 m the roof would be inside the view and the property gone (R1-9). |
| `eight_walking_players_hold_the_tick_budget_and_the_steady_rate` (:845-906) | a 10 s wall walk; `mean_walked >= 12 m`; tick budget; steady ≤ 256; `inputs_refused == 0`; `stalled_walking == 0` | walking into ground that wasn't held, at scale | walk span **P**: 300 ticks counted, the same span in simulated time, with walkers starting from the spawn spacing. Mean metres walked ≥ 12 m over the suite's 300 ticks or a longer span, a floor that stays as the span grows, as a wall of the terrain stops a walker for good, so the distance grows far less than the ticks (the suite's 300 ticks walked 23.3 m, the measured run's 1000 ticks 25.8 to 26.6 m); not a speed per input (R1-8). Steady over the 300 ticks' elapsed time `report` and **M** `world` (R2-5, C4); `inputs_refused` **K**; `stalled_walking` was **K**, a named empirical exception, and flaked on the reference machine (step 6: one step of 8000 with no load overrun, as each walker's path follows when the host let it join and send), so it is **M** `world`: `walk.steps_stalled`, reported and compared, not judged, as a limit on a figure that follows join timing fails at random. Tick split. | merged → `world::crowd` (walk) |
| `eight_players_opening_their_view_distances_at_once_keep_the_tick_rate` (:914) | waits; tick budget | eight views opening at once, at 40 × 24 | **G**; tick split | merged → `world::crowd` (open) |
| `a_join_among_seven_idle_players_misses_no_tick` (:961-1012) | `join_and_open` waits (the CI abort); tick budget | a join doesn't stall the others | **G**; tick split. Review 5's rename request is settled: the phase is named for what it holds. | merged → `world::crowd` (join) |
| `eight_players_join_within_the_budget_as_strangers_and_as_known_players` (:1550) | slowest join ≤ `JOIN_LIMIT` 5 s (wall); `sessions_started == 16` | join to playable | join time **M** `world` (the viewer's join, one client, as D-CBCY4M2MH23FPM7A states it); `sessions_started` **K**; waits **G** | merged → `world::crowd` (join) |
| `dig::eight_players_building_at_every_tick_hold_the_tick_budget` (:1720-1768) | 8 s wall; `applied × 4 >= sent × 3`; tick budget; busiest ≤ burst | building at scale | span **P**: 240 ticks; **P** the accounting identity, applied + denied + unstored + stalled == sent, with every denial reason in an allowed set and no count fixed per reason (L-IR7E26O44WORR6HL: Unseen spreads from 31 to 158; R1-8); busiest window **M** `world`, the build phase's bytes over its elapsed time `report` and **M** `world` (R2-5, C4); tick split | merged → `world::crowd` (build, players gathered first; R1-9) |
| `dig::clients_agree_…_dig_and_build`, `…_on_a_lossy_link` (:1687) | waits; tick budget | edit consistency | **G**; tick split | kept. They fold into `world::crowd` (build) with the link as a parameter only if that phase holds every assertion they hold; step 5 decides and says which. |
| `the_client_view_distance_walked_in_a_straight_line_holds_the_budgets` (:1350-1451) | pump count; pump p99 (thread CPU); `out_of_pages == 0`; tick budget; `peak_kbit` on 20 ms windows; `chunks_wanted <= resident`, `chunks_let_go > 0`; waits; printed filled/near seconds, slowest look, input latency | the client's streaming over a six-chunk walk at the full view distance | counts **K**; pump p99 **R** in debug (a scheduled-late thread pumps more each call, so its CPU follows scheduling; R1-10), release **M** `world` (viewer); the 20 ms peak **M** `world`, the walk's bytes over its elapsed time `report` and **M** `world` (R2-5, C4); tick split; waits **G**; prints `report` → **M**, the join's in `Viewer::joined` (input latency when it sent inputs, session and table bytes, the pump's p99 as `viewer.join.pump.p99_high` and its whole summary printed), the walk's in `Viewer::walk` (each `look_from`, pages live when drawn and at most) | merged → `world::viewer`, with the same six-chunk `look_from` walk and every assertion (R1-8) |
| `drawn::an_edit_is_drawn_within_a_few_frames_of_its_arrival` (:1290) | `REMESH_FRAMES_LIMIT` 4, release only; `SETTLE_FRAMES` 600 | remesh latency in frames | debug **K** (frame-count guard); the 4 frames **M** `world` (viewer) | merged → `world::viewer` (edit drawn) |
| `players_limit` (ignored, :1031) | prints a verdict | the players trial's rung: N players on one circle, all seeing all | unchanged; slice/limits owns it (R1-17) | kept |
| `players_trial::a_rung_breaks_on_its_budgets_…` | pure | the verdict | **K** | kept |
| `dig::eight_players_building_in_view` (ignored, :1788) | tick; standing ≤ steady; building ≤ burst | building, measured | **M** `world` (build) | measure (deleted once the scenario prints its figures) |
| `mesh_job::bench` (ignored) | prints | mesh cost | a micro-bench, asserts nothing | kept |

### server/tests/scenarios, night.rs, doll.rs, server and core src

| Where | Assertion | What it protects | Fate |
|---|---|---|---|
| link.rs `a_client_joins_hears_the_ticks_and_leaves_cleanly` (:62) | rate within floor..ceiling via `sent_kbit_per_s_since` (wall) | the tick stream's rate | **R**: link.rs:55-57 already hold the link's bytes per tick between the tick payload and `TICK_WIRE_BYTES_LIMIT` (R2-14) |
| link.rs (:73) | `ended.age >= …` | ages only grow | **K** (R1-7) |
| link.rs (:81) | `busy_wall.count == ticks` | every tick timed | **K** |
| link.rs (:82) | `lateness.percentile(0.5) < tick_period()` | the sim's clock keeps time | **R**: sim.rs's `Clock` tests on synthetic instants hold the logic; lateness p50 and p99 are **M** `world` |
| link.rs | tick budget | tick | tick split |
| walk.rs:172 | `acknowledged < 5 s` | the late input is applied | **R**: the assertion above it already pins the applied tick between the last heard and the one that told of it; `Wall` keeps it from coming back |
| cache.rs:406 | `started.elapsed() >= patience` | let go only after its patience | **K** `guard` (a lower bound on a timer the code owns) |
| cache.rs `LET_GO_WITHIN` 10 s; inputs.rs:16 `PATIENCE` 20 s | `tokio::time::timeout` | that a wait ends | **G** (cache raised to `HANG_GUARD`; inputs already sits above a closed session's patience) |
| terrain.rs:52 | sleeps 2 × `WANT_LATENCY` so the centre's answer is in flight first | answer ordering | **P**: no link latency; wait until the server's `chunks_served` holds every answer the centre's want is owed, the centre and its neighbour columns. Answers and refusals share one ordered stream, so all sent means none still to arrive after the refusals, which the conditioner's count would not have said (step 4c; R1-24) |
| night.rs `frames_until(5 ms, 2000)`; `night_falls_on_the_servers_clock` | frame-count guards; sky against the server's tick | the sky in simulated time | **K** |
| server/src/sim.rs:1104 | with `Building::Slowly(3 ms)`, `load_overruns > 0` | the sim waits for slow loads | **K**: ticks run back to back, and load only slows the loads |
| server/src/residency.rs:472 | a slow build thread (5 ms) leaves the sim waiting | the wait at the boundary | **K** (R1-7) |
| core/src/thread_cpu.rs:86 | a 20 ms sleep uses < 17 ms of CPU | the CPU clock reads CPU | **K** |
| core metrics, conditioner, pacer tests; sim.rs `Clock` tests | synthetic `std::time::Instant` offsets (R1-22) | | **K** `synthetic` |
| core/tests/doll.rs, manifest.rs; server/src/actors.rs pillar test | printed | | `report` |
| keys.rs, handshake.rs, doll.rs | no timing | | none |

### Product timers inside every server test (R1-7)

| Timer | Where | Risk in a test | Fate |
|---|---|---|---|
| `join_patience_ms` 5000 | content/local/server.ts | a client starved for 5 s mid-join is let go | **G**, raised to 30 s, half of `HANG_GUARD`, so a wait the timer decides ends before the guard (R2-13). `start_server_on` sets it before the test's own `change`, so a patience test (cache.rs:379) keeps its value. |
| `idle_timeout_ms` 10000 | :5 | a starved session times out | **G**, raised to 30 s the same way |
| `content_patience_ms` 30000 | :7 | already far above a fetch | **G** as it is |
| `DECLINE_PATIENCE` 2 s | core/src/net/server.rs:79 | a decline's answer starved for 2 s isn't sent | **G** for now. It is a constant in core, so tests can't raise it. If it ever fires in a run, it moves into the content and is raised in tests. Recorded as a risk. |

The patience tests (cache.rs, inputs.rs) keep their short values. Their assertions are lower bounds (**K** `guard`) or hang guards.

### Elsewhere

| Where | Assertion | What it protects | Fate |
|---|---|---|---|
| capi/tests/c_api.rs:723, :866, :1212 (20 s); core/src/replica.rs:2345, :2848, :2968 (20 s) | waits | that a wait ends | **G** `HANG_GUARD` |
| core/src/content/cache/tests.rs `START_LINE_WAIT` 30 s | wait | | **G** |
| tools/harness/tests/supervise.rs:32-37 | waits ≤ 5 s for a file, sleeps 100 ms, asserts the orphan (`sleep 1`) and the supervisor still live | the supervisor outlives its orphans | **P**: the orphan blocks reading a FIFO that the test holds open, so "still alive" is a state the test holds |
| tools/harness/src/wait.rs:232 | a real 1,100 ms sleep, then "waited 0 s" | the wait's arithmetic | **P**: an injected clock in `Made`; saves 1.1 s |
| tools/harness/tests/trial.rs | `sleep 4243` sentinel | | none |
| client/src/ui_test_main.c:49, :1073, :1136 `STOP_WAIT_MS` 1000 | `check(ui_host_stop(host, 1000), "the base mod's thread ends")`: the thread stops within 1 s of wall (R1-7) | the mod thread ends on request | **G**: raised to 10 s, matching `CASE_CAP_MS`, with the time it took printed |
| client/src/ui_test_main.c:44 `CASE_CAP_MS` 10 s; `FRAME_MS` 2; `now_ms`, `sleep_ms` (:1048) | guard; pace | | **G**; `pace` |
| client UI cases' frame, load and grace budgets (ui_host.c:113 `thread_cpu_ns`) | thread CPU | the UI's cost | **K** |
| scripts/prune-builds-test.sh:167-177 | waits at most 5 s (50 × 0.1) for the `sleep 60` process to be in its folder; that process lives 60 s (R1-7) | a prune leaves a folder in use | **P**: the busy process writes a FIFO after its `cd`, the test reads it, then the prune looks; the process blocks until `stop_on_exit` instead of a 60 s sleep |
| scripts and harness: content-derived guards plus `GUARD_MARGIN` in `tools/harness/src/run/guards.rs`, `timeout 60` in ui-test.sh and unit-test.sh; env.sh `player_join_seconds=30`, `server_log_address` 10 s; frames.sh 120 s and 240 s; the harness's window-play `play_hold` (`tools/harness/src/window.rs`) | process guards and holds | that a step ends | **G**. window-play's "playable after …" is printed only. |
| CI's Scenarios step: doll-grounded, sky × 4, crowd, pitch, walkers, action, first-person (ci.yml:108-121) | draws and ends clean; shots | evidence of a feature's look | no timing. Their accretion, one visit per feature, is the drawn side of the same problem (R1-18). Folding them into `frame`'s visit as steps with shots is out of scope here and filed as backlog (Harvest). |

### Counts by fate

Counted by `rg` over the table rows. A row can carry more than one fate, so these are rows by mark. "Tick split" rows count under both **M** and **K**.

The inventory has 67 rows.

| Fate | Rows | Notes |
|---|---|---|
| **M**, a figure in a measured scenario | 20 | 5 of them only through the tick split |
| **P**, a proxy in the suite | 11 | |
| **K**, kept, already host-independent or a named empirical exception (Approach 1) | 32 | 5 only through the tick split. Pass 3's 6 rows with a whole-phase rate `ceiling` keep their mark for their other checks; the ceilings themselves are now **M** (C4), and the low-rate stream's row gains the pacer's lower bound |
| **G**, a hang guard | 20 | |
| **R**, removed | 7 | the network floor's assertion, `serving_content`'s floors, `settled`, link's lateness and rate lines, walk.rs's 5 s, the pump's debug p99 |

Seven rows only print (`report`) or hold a sentinel.

## Shared scenarios

### `support::world`: one setup, two suite tests, one measured scenario (R1-1)

What pass 1 got wrong: eight clients each meshing the full 128 m view in one process are heavier than any test today, so they would break the suite's time. In measure mode they would mostly measure the clients starving the server. That is why today's eight-player tests use 40 × 24, "short enough for eight clients in one process" (world.rs:916-921, L-2F3F3OPZ7SQ2PKS6).

So the setup has two roles:
- **the crowd**: up to eight players at the 40 × 24 view distance;
- **the viewer**: one client at the full 128 m × 48 m view distance.

Two suite tests and the measured scenario use it:

| | `world::crowd` (suite, debug) | `world::viewer` (suite, debug) | `scenario::world` (measured, release, ignored) |
|---|---|---|---|
| Players | 8 at 40 × 24 | 1 at 128 m × 48 m | the viewer plus 7 at 40 × 24 |
| Phases | join (eight strangers, then the eight again as known players); open (all eight at once); join among (the last left, and a fresh client joins among the seven idle); build (240 ticks, the players where they spawned, two metres apart and in one another's reach, so no walk to gather them); walk (300 ticks from the spawn spacing, diverging); leave | join to playable; the six-chunk straight walk by `look_from`; edit drawn | join; open; stand; build; walk; desk (a tick full of fresh-chunk edits at the cap); the viewer's join among the seven, walk and edit drawn |
| Asserts | the **K** and **P** rows above | the same | nothing: it prints `figure` lines |
| Runs | first under nextest, with `world::viewer` in a test group of one thread, as the viewer's join beside the crowd's meshing took longer on CI than the two in a row; own override `terminate-after = 30` (300 s) | after or before `world::crowd`, never beside it | on the reference machine only |

Rules for the code:
- **Phases return checks instead of asserting.** Each test asserts once at its end and names every failed check by phase. A phase's preconditions are waits, not checks. One failed check no longer hides the rest. A panic still ends the process, though (D-LBWFFPODJ6TRMWGB: the panic hook aborts): a wait that reaches `HANG_GUARD`, an `expect`, or a panic in the code under test. So a phase that hangs still hides every later phase, and the guard's message names the phase it was in (R2-15).
- **Parameters.** The phases' spans are parameters of `support::world` (`Spans`: the suite's and the measured run's), and the crowd's size is. The link conditions and the capacities are not yet: the lossy and pushed-back tests stay tests of their own (step 5), so nothing needs them, and the variant that first does adds the parameter, rather than becoming a scenario of its own.
- **Time per phase** (R2-2). Each phase `report`s `phase.<name>.seconds`, and `suite-times` prints crowd's and viewer's phases at every merge. A phase that grows shows by name.
- **Time targets, pinned and gated** (C4). Step 5's prototype runs on CI, and each of the two tests gets a target from it, 1.5 × the prototype's time, written as a number in a tracked file that `suite-times` reads (step 5 names it). The target moves only in a reviewed commit that gives the reason, never by drift (PILLARS.md, Zero drift). `suite-targets` fails CI's test step (scripts/test.sh) when either test is over its pinned target, as the summary step fails no job. Pass 3 tied the target to 1.5 × the median of main's last 5 runs; that ratchets: each merge that adds under half the time lifts the median, and the limit with it, so it caught sudden growth and never the slow runaway the split rule is for. The rolling median stays as a shown line, a test over 1.2 × its median of 5 is named in the summary, but it gates nothing. It is the one time gate on a single test, and it exists because these two are where features accrete.
- **The split rule.** A phase that would take its test past its target doesn't go in. It goes into a sibling test, `world::<name>`, that runs the same `support::world` setup with another parameter set, and that sibling is a ledger line with its reason ("crowd is at its target"). The setup stays one; only the serial chain is cut.
- **Release bounds until step 6** (R2-9). `world::crowd` and `world::viewer` carried the release-only asserts of the tests they replace under `cfg!(not(debug_assertions))`: the 8 ms tick p99, the four remesh frames, the pump's release p99, `JOIN_LIMIT`, and the loads and ticks the sim waited for held to none. Step 6 removed them, and every other bound the suite held only in a release build, in the merge that makes `scenarios judge` hold the same budgets, from trials.json, where each is written once. The suite holds what it holds alike in every build: the tick to its period, generation's work to 100 ms, an edit to the larger of its share of the period and 1.56 ms; no test branches on the build. The budgets are the measured `world` scenario's to judge: the tick's p99 in every phase and a tick full of the desk's edits (`desk.full_tick.cpu`, so an edit fits its share of the 8 ms), generation's p99 (`world.generation`), and the loads and ticks the sim waited for. Only the players trial, which judges rungs of its own, reads the 8 ms and the 256 kbit/s from trials.json (`support::budget`). The rate ceilings, steady 256 and burst 8,000 kbit/s, were never among them: a rate over wall time is a `Kbit`, which nothing compares, so from step 5 until step 6 they were figures no run judged, and the roof's still are (PLAN, risks).
- **Today's times** of the tests these two replace, on CI run 48545518480:

  | Test | CI time |
  |---|---|
  | `eight_walking_…` | 13.8 s |
  | `dig::eight_players_building_at_every_tick_…` | 11.7 s |
  | `a_join_among_seven_…` | about 10.7 s |
  | `eight_players_opening_…` | about 5 s |
  | `eight_players_join_…` | about 2 s |
  | `the_client_view_distance_walked_…` | 11.2 to 12.3 s (18.6 s on deb15) |
  | `drawn::an_edit_is_drawn_…` | under 1 s |

  That is about 55 test-seconds over seven tests (R1-20). The saving comes from five fewer server-and-eight-client setups. The walk keeps its span in ticks.

**Measure mode.** The per-client figures come from the viewer alone, as D-CBCY4M2MH23FPM7A states them for one client: join to playable, pump p99, remesh frames, input latency. The server's figures are tick CPU p99, wall p99, `load_overruns`, `missed_ticks`, lateness, steady kbit/s per player and the 20 ms burst peak, generation work p99, CPU per desk edit and network live bytes over the walk. The crowd's build adds the slowest player's p99 from an edit's arrival to its being shown (`build.edit_shown.p99_high.slowest`, wall time), a figure no budget judges yet.
- **Own load.** They are judged under the scenario's own load, seven light in-process players and one full viewer, and the design says so in the scenario's doc. The single-player server already shares its machine with a client (D-B55FU43Y54ZJ5EEM), so one full client beside it is the real case.
- **Player count.** The decision sizes a server for eight and tests it with two (D-CBCY4M2MH23FPM7A, R1-25). The scenario seats eight, the sized count.
- **Sample counts.** Every percentile figure needs enough samples (R1-11). A tick p99 is read over at least 1,000 ticks a phase (34 s at 30 Hz); a phase shorter than that reports p95 instead.
- **Join to playable is one sample a run** (R2-18): the viewer joins once. It is judged against its budget (5 s, trials.json `join`) and printed in the comparison, but not flagged as a regression, since one sample can't separate a change from noise.

### `frame`: the drawn client

| | |
|---|---|
| World | The standing frame scenario as it is (`harness run frame`, tools/harness/src/run/frame_run.rs): one long visit in the windowed client. "Each slice that draws something adds it here at the count play has." |
| Check mode | Separate code today, said plainly (R1-18): the suite's drawn steps (`window without assets`, `window ui`, `window play`) and CI's Scenarios step check that the client draws and ends clean. None asserts a time. |
| Measure mode | `frame-unsynced`, then `ui-screen`, on the reference machine's display and GPU (D-NBONQOCRU2UWE2FN) |
| Measures | GPU p99, main-thread CPU p99, the most any system takes, resident and GPU memory, first frame, connect to playable, the UI's cost with a screen up |
| Budget source | D-CBCY4M2MH23FPM7A, through tools/harness/trials.json `budgets`, the trials' one home per number |

The trials (actors, view, players) stay slice/limits' own and unchanged (R1-15, R1-17).

`bench` measures one long visit's tick and bandwidth with "the budgets … not set yet". `scenario::world` measures the same things, judged, so bench leaves the run lists once `scenarios` is in Evidence. The amendment to D-CBCY4M2MH23FPM7A's Decision names `world` where it names "the bench" (R1-14).

### How a feature adds a test or a measure

- **Unit behaviour.** A module's behaviour gets unit tests in the module, with no server.
- **A phase.** Behaviour that needs a server and players becomes a phase or a step in `support::world`: a function on its shared state (the server, the players, the counters before and after) that returns its checks and figures. It runs in `world::crowd` or `world::viewer` and in `scenario::world`, so the check and the measurement are the same lines. That is less code than a new test: no setup, no waits, no ledger entry. Its seconds show by name at every merge, and when its test is at its time target it goes into a sibling `world::*` test instead (the split rule above), which is a ledger line.
- **A figure** is `report("phase.kpi", value, unit)`. A budget for it is one entry in trials.json's `budgets` with the deciding record as its `ref`, agreed with slice/limits while that slice is open. A figure with no budget is recorded and compared, not judged.
- **Drawing** goes into `frame`'s visit, as the `frame` run's definition says.

### The ledger of server tests (R1-13, R2-3)

`server/tests/servers.txt` lists every test that starts a server or a `ScriptedClient`.
- **Compiled in.** support reads it with `include_str!("../servers.txt")`, so the release `world` test binary carries it into the bundle and needs no checkout on the reference machine (scripts/build.sh:146, :269-271; scripts/world.sh:37; D-RU5OXNOXJ2EKDEIZ). Cargo rebuilds the tests when it changes.
- **Keyed by binary and test.** An entry is `<binary>::<test path>`, for example `world::dig::eight_players_building_at_every_tick_hold_the_tick_budget`. The binary is `env!("CARGO_CRATE_NAME")` inside `mod support`, the test file's crate name, with `-` as `_`, which the harness's ledger check keys by too; the test path is the thread name libtest gives (under nextest and under `world.sh --test-threads 1` alike). server/tests' 12 files compile into several binaries, so a bare test path could collide.
- **Enforced at the start.** `start_server*` and `ScriptedClient::start*` panic when the key isn't listed: "this test starts a server; extend a shared scenario, or add `<key>` to server/tests/servers.txt with the reason no shared scenario holds it" (step 3's wording, as `support::world` arrives only in step 5). This catches indirect starts through helpers, which no `rg` would.
- **Grandfathered seed.** Today's tests go under a heading "before 2026-12-10, not judged", one key a line, with no reasons. Writing about 90 reasons in bulk would invent them after the fact and teach readers the column is boilerplate. Only entries below that heading carry a reason, and the unit review judges just those.
- **Ignored tests too.** The `#[ignore]` tests that world.sh and trial.sh run (`players_limit`, `scenario::world`, `eight_players_building_in_view` until it goes) are listed like any other.
- capi's tests start their servers through their own code (capi/tests/c_api.rs). Whether they join the ledger is step 3's call; it says which.

Adding an entry is a line in the merge diff that the reviewer sees, and removing tests shrinks the seed.

## The measured run

- **Command.** `mise run deploy <unit> scenarios`.
  - deploy builds the bundle on the build host (`build.sh linux --bundle`, which builds the release world-test, D-OYBWMZNHOF2TQXQH) and ships it. It builds nothing on the reference machine (D-RU5OXNOXJ2EKDEIZ).
  - The bundle run `scenarios` (scripts/scenarios.sh) runs five parts in order, each under its own stamp: `world` (`world.sh --ignored --exact scenario::world`), `frame-unsynced` (`harness run frame-unsynced`), `frame-players` (`harness run frame-players`), `frame-eyes` (`harness run frame-eyes`) and `ui-screen` (`ui-screen.sh`).
- **Drawn** (R2-17). With `frame-unsynced` and `ui-screen` in it, `scenarios` is a drawn run, so it is listed as drawn and measured in `tools/harness/src/runs.rs#TABLE`, and a software-render environment voids all of it. A second run, `scenario-world`, runs only `world` and is undrawn, for a target or a moment without a display.
- **The lock.** `scenarios` is a measurement (`budget_run_measures`).
  - It waits for a quiet machine without the lock, then takes `MORK_DEPLOY_LOCK` exclusively for the whole run.
  - Each script finds itself measured and doesn't wait again, as a trial's rungs don't.
  - A void part makes the run void (exit 3) (D-V5L3RY3OGNJDL3DT).
- **Judging.** `harness scenarios judge <run folder> <scenarios|scenario-world>` reads the `figure` lines and the frame runs' figures (logs.rs already parses those), judges them against trials.json's `budgets`, and writes `report.json` and `report.md`. It judges only a valid run: void comes first (D-V5L3RY3OGNJDL3DT), and a void run is neither pass nor fail and is run again. A valid run over budget is **failed at once**, and recorded as failed (C4). Budgets are absolute: `load_overruns` and `missed_ticks` above 0 are a breach (D-CBCY4M2MH23FPM7A: none allowed), whatever the comparison below allows.
- **Recording.** After `harness logs-hold`, `harness scenarios record` adds the report, keyed by the stamp's machine, the code identity (D-RD4M4XKIL3AKTVZI) and the commit, to the results store (owner question 1). Each run gets its own immutable entry, a run id with its report, stamp and logs, never overwritten by a later run (C4). A deploy's own folder is overwritten by the next run of the same name (L-F6CYOPBOJF6EGS23), so it can't be the store. Void runs are recorded too, as void, so the store shows what the machine was spent on, and never enter a baseline.
- **Comparing** (R1-11, R2-8). `harness scenarios compare` judges each figure against two references on the same machine and parameters:
  - **the baseline**: the median of the last 5 standing, valid main-line runs of the same run on the same machine and setup (the anchor alone until 5 exist). A run stands once it is the anchor, or compared against a reference with no flag and no breach, or the confirmation of one that was not; a run compared against nothing, as the first ones are, stands only once pinned, and the one a confirmation reran gives its place to the confirmation;
  - **the anchor**: a run within every budget pinned by the lead or the owner, which moves only by their choice, so creep can't become the new normal. Until one is pinned the store is held: the daily run waits rather than build a chain of runs compared against nothing.

  A figure is **flagged** when it is worse than either reference by more than a fixed share: 10 % for times, 5 % for bytes and memory. Counts that are 0 when healthy (`load_overruns`, `missed_ticks`) get an absolute allowance instead, 1 over the reference, since 5 % of 0 is 0. That allowance is for the relative comparison only, never for the budget: one missed tick is no regression flag, and still a budget breach (C4). Pass 2's median-absolute-deviation term is cut: on 5 runs it is 0 whenever three values are equal, which is the usual case for counts and bucketed percentiles. A figure of one sample is printed, not flagged, by its unit: a span timed once is in seconds, and every statistic over samples in microseconds (join to playable, the phases' seconds).
- **Confirming before acting** (C4). The raw run verdict and the confirmed incident are kept apart:
  - **Only valid runs count.** A void or broken confirmation neither confirms nor clears a flag or a breach. The store is then held, saying why, so that the lead looks before the commit is confirmed again by hand (`MORK_SCENARIOS_CONFIRMS`), as a second unattended attempt would spend the machine on the same doubt (D-V5L3RY3OGNJDL3DT).
  - **A breach compared before any anchor existed** has no flag to confirm, but is confirmed once an anchor is pinned, as a budget is absolute.
  - **A budget breach** in a valid run stays recorded as a failed run at once; it is never shown as passing while it waits. The confirming run, a second valid run on the same commit, decides only escalation: a backlog item, and a bisect when the range holds several commits.
  - **A relative regression** (a flag, not over budget) is repeated on the same commit, and filed if the repeat flags it too. One noisy run costs one run, not a bisect.
  - **Frozen references.** The first run records which runs made its baseline and which its anchor; the confirming run is compared with those same references. Recording the first run never moves the baseline it is confirmed against. A run still unconfirmed enters no baseline.
  - A figure is filed once, and stays one item while it is flagged against the same anchor.
- **When** (R1-4, R2-7). Not per merge, and not "whenever the lock is free":
  - **Daily.** One run a day on main's head, started by a systemd user timer on the build host (`mork-scenarios.timer`, early morning), so it needs no drive session.
    - **Coverage, per scenario** (C4b). The store keeps a coverage cursor for each scenario (`world`; the drawn parts `frame-unsynced`, `frame-players`, `frame-eyes` and `ui-screen`): the commit of its last valid, main-line measurement. Only a valid run on a first-parent commit of main, scheduled or on demand, advances it, and only for the scenarios it ran: a `scenario-world` run moves `world`'s cursor and not the drawn parts'. Void runs, branch runs (units' claims) and bisect midpoints are recorded with their kind and never move a cursor.
    - **The skip.** The day is skipped only when nothing is owed: no void retry and no confirmation is outstanding (those always run, D-V5L3RY3OGNJDL3DT), and for every scenario each first-parent commit since its cursor touches nothing a measurement can see (C4). The test is by exclusion, so nothing that matters is missed by a list: a commit counts unless every path it changes is a record or a doc, that is under `.work/` or a Markdown file outside `content/` (C4b narrowed it: pass 4 also excluded `.claude/`, `.githooks/` and `.github/`, which are configuration and code, not docs; they now count, at the cost of a few needless runs). Everything else counts: the runtime sources (core, server, capi, client, content, test-support), the root `Cargo.toml` and `Cargo.lock`, the build's config and scripts (`mise.toml`, scripts/build.sh and the zig and bundle scripts; D-RST3TMLDWCF77PJZ shows a build profile alone moves the figures), the asset pins (`assets/skelly-release.json`), and the measured scripts and harness themselves (scripts/world.sh, frame*.sh, ui-screen.sh, scenarios.sh, tools/harness).
  - **On demand.** A unit that claims a performance effect evidences it before finalize; the lead runs `scenarios` after a merge it judges risky.
  - **A cap.** At most 4 runs a day of `scenarios` or `scenario-world` on the reference machine, the scheduled run, units' claims, confirming reruns and bisect midpoints included. It covers these scenario runs only; trials and other deploys are not counted. A void attempt counts once it has held the reference machine's lock (it spent the machine); one that voided in its quiet-wait without the lock does not. Past the cap, the work waits for the next day. A day's loop also stops on a round that kept no run or left the store owing what it owed before, a confirmation is run once unattended, and a void or broken one, or a commit tried 3 times, holds the store for the lead. Each run is a release bundle build on the build host, a quiet-wait of up to an hour, and about 4 minutes or more on the reference machine, which other projects, slice/limits' trials and units' deploys share (D-4DCUEZRCVRYPM5K4, Why). The cadence and the cap are owner question 6; 4 is a resource choice, not a measured optimum.
  - **What the cap costs** (C4). Four runs are not four investigations: a scheduled run and its confirmation take half a day's allowance. A day's range of about 27 merges takes about five bisect midpoints (log₂ 27), before any midpoint is repeated, so attribution can span two or three days. And a unit whose finalize waits on its own measured run can wait a day when the cap is spent. The lead orders a day's runs: units' claims first (they block finalize), then confirmations, then bisect midpoints.
  - The rate is why: this checkout's main has 179 first-parent commits since 2026-12-09, and review 2 counts 27 merges on 2026-12-10 alone.
- **A regression or breach in a range of several commits** is bisected afterwards, within the cap. Deploy has taken the target's lock since 1d6fee58 (2026-12-09), so every later commit can be bundled and measured (L-FXJDTYU3CTE6LPPL rules out only earlier ones). The lead bundles the range's midpoints and measures them, and the commit found is named.
- **Ownership.** The merged unit is usually closed by the time a run reports. So the lead files one backlog item, marked as performance work, per confirmed regression or breach, naming the commit or the range and the figure. That is where the answer lands, and D-N7G7P7MV55V2NHX2 is amended to say so.
  - A unit that claims a performance effect measures it itself before finalize, with the smallest existing measured run that answers its claim (AGENTS.md, pull rule; C4): `scenario-world` for a server-side claim, one of the frame runs or a trial for a drawn or trial-shaped one, and the full drawn `scenarios` only when the claim spans both. That run is how its `perf:` line is evidenced.
  - What is measured and what is not needs no bookkeeping beyond the store: each scenario's coverage cursor against main's head says it, with the outstanding retries and confirmations beside it (cut from pass 2: the drive log's measured and pending marks; C4b: the last recorded run is not that cursor, since void, branch and bisect runs are recorded too).
- **Cost.** The measure spans give 1,000 ticks a phase, so `scenario::world` takes about 4 minutes and the frame runs a few more. That is an estimate, to be measured in step 6 and recorded.

## Growth visibility

- **Per-test times.** nextest writes JUnit (`[profile.default.junit]`). `harness suite-times <junit> [--against <junit>…]` prints:
  - the test count and its change against main;
  - total test-seconds against the median of main's last 5 CI runs, not one run (R1-12). Kept although review 2 offered it as a cut: crowd's and viewer's median lines need main's last 5 junit files anyway, so this line costs nothing more, and it is shown, not gated;
  - `world::crowd`'s and `world::viewer`'s phases with their seconds, each test against its pinned target (the one gate here, R2-2, C4), and each against 1.2 × its median of 5 (shown, not gated);
  - the 10 slowest tests with their change;
  - the tests added and removed, by name, with times;
  - any test over 5 s, listed by name.
- **Where it shows.** CI's linux job uploads its junit and downloads main's last 5 (`gh run download`, reading CI only), and writes the comparison to the job summary. The lead reads it on the dispatched run before each merge. Nothing is copied into the drive log: the job summary keeps it (R2-19). test.sh prints the same locally.
- **What is a gate and what is shown.**
  - Deterministic gates at every merge: the ledger, and the wall check.
  - Time gates: CI's 105 s hold on the non-drawn suite as a whole, kept, and crowd's and viewer's pinned targets on those two tests.
  - Shown, not gated: test-seconds and the slowest tests, because they are noisy.
- **The rule** (AGENTS.md, a new section "Adding a test"):
  1. Unit tests in the module first.
  2. Behaviour that needs a server is a phase in `support::world`, or in a sibling `world::*` test when its test is at its target; drawing goes in `frame`'s visit.
  3. A new server-starting test goes in the ledger with why no phase holds it.
  4. No assertion on wall time, except a hang guard or a lower bound on a timer the code owns (marked `guard`). Performance is a figure.
  5. A unit's performance claim is evidenced by the smallest existing measured run that answers it (`scenario-world`, a frame run, a trial, or `scenarios`).
- **Review.**
  - The unit review's brief carries `suite-times` and the ledger's diff, and asks whether each new entry's reason holds.
  - A fifth overarching review item reads the CI job summaries of the merges since the last review and the results store's coverage cursors: ledger entries added against phases added, crowd's and viewer's phase times, tests over 5 s, and how far main's head is past each scenario's cursor.

## CI after the change

The linux job stays: check (which now includes the wall check), `mise run test` (MORK_CI=1), pinned assets, the Scenarios step. So does the windows cross-build. What changes:
- **Added:** junit upload, the `suite-times` summary with crowd's and viewer's targets gated, and the ledger enforced by the tests themselves.
- **Kept:** the 105 s hold on the undrawn steps, as the aggregate gate on the non-drawn suite's time at every merge (owner question 2); crowd's and viewer's targets gate single tests beside it. It sat at 77 to 80 of 105 s in the three CI runs this design read (48545518480, 48542600823, 48535547901). This slice's merges should lower it.
- **Kept:** the 120 s for the whole suite, judged on the build host's measured run (task/suite-stamp).
- **Kept:** nextest's `terminate-after`, and the jobs' `timeout-minutes` (linux 24, windows 9).

The nextest priority-10 override starts every mork-server test first and together. That was the main source of the CI runner's contention in the abort (R1-16). Step 5 revisits it, once five setups have become two.

## Draft decision

```
status: proposed
importance: structural
read_if:
  - you add a test, or a test asserts a time
  - you judge a performance figure or a regression
  - you add a phase to a shared scenario, or a server test
refs:
  - server/tests/support/mod.rs#STEP_LIMIT
  - scripts/check.sh
  - tools/harness/trials.json
  - .config/nextest.toml
  - .github/workflows/ci.yml
  - AGENTS.md
```

Every ref above resolves on main today, so step 1 can record it and `check` passes (R2-10; dev-proc's `check` verifies every ref). Each later step adds its own refs as its code lands, and step 7 checks the full set:
- step 2: `server/tests/support/mod.rs#HANG_GUARD` (replacing `#STEP_LIMIT`) and `#Wall`;
- step 3: `server/tests/servers.txt`;
- step 4b: `core/src/net/client.rs#load_fetched`;
- step 5: `server/tests/support/world.rs`;
- step 6: `scripts/scenarios.sh` and `tools/harness/src/scenarios/mod.rs` (the harness's scenarios are a folder, the judging and the store apart).

Title: **The suite asserts no host's speed, past a few named margins; performance is judged in shared scenarios on the reference machine; a feature extends a scenario before it adds a test** (C4: pass 3's "only what holds on any host" claimed more than the kept checks hold)

> ## Context
> The suite did three jobs: the correctness gate, a performance gate through wall-clock bounds, and each unit's proof by a new test. The bounds failed on the shared build host (3 to 7 failures a suite at load 11 to 34) and on CI (the join among seven, three aborts in five runs; a heap total read at a moment), while a pass proved nothing about the reference machine (D-RU5OXNOXJ2EKDEIZ). A test per unit grew test code by 19 k lines in ten days (owner, 2026-12-10).
>
> ## Decision
> - The suite asserts counts read after an event the code emits, outcomes in simulated time, and lower bounds on timers the code owns, which load only makes safer. Other wall readings are hang guards or printed figures.
> - A few kept checks are empirical margins, not host-independent, and are named as such: thread CPU against coarse debug limits no tighter than measured figures allow, the pushed-back client's input margin, and the proxies that may flake (`stalled_walking`, the build accounting's denial set). One that flakes moves to a measured figure; it gains no slack.
> - Performance is judged on the reference machine in measured scenarios, recorded with their stamp (D-RD4M4XKIL3AKTVZI) and compared with a rolling baseline and a pinned anchor. `world` shares its setup with the suite's `world::*` tests; `frame`'s correctness checks stay separate code (the suite's drawn steps and CI's Scenarios step).
> - A feature extends a shared scenario before it adds a test; a test that starts a server says why no scenario holds it. The shared tests hold a pinned time target, changed only in review with its reason, and a phase that would pass it goes into a sibling on the same setup.
>
> ## Why
> A bound that measures the scheduler fails on load the test does not own and teaches reruns (L-2F3F3OPZ7SQ2PKS6). One setup in two modes makes extending the measured path cheaper than writing a test, so the easy thing is the right thing. A rolling baseline with an anchor catches what a budget's headroom and creep both hide; a pinned target, not a rolling one, keeps a test's time from drifting up merge by merge (PILLARS.md, Zero drift).
>
> ## Consequences
> - Most budget breaches show after the merge, in a daily run on main. A valid run over budget is recorded failed at once; a second valid run on the same commit, against the same references, confirms it before a performance backlog item owns it and a bisect runs over the range when it holds several commits. Void runs confirm and clear nothing.
> - The network runtime's heap growth is measured evidence, compared run to run, not a merge-time assertion.
> - The release limits leave the debug suite.
> - The network runtime's heap totals are figures, not assertions, because no event orders quinn's frees; a free the code orders is asserted on the thread that does it.
> - The trials stay slice/limits' own.
> - How to add a test is AGENTS.md's.

Amends five records (the lead edits these on main, with the decision):
- **D-4DCUEZRCVRYPM5K4.** Its Consequences gain: the suite's growth shows at every merge against main, with the ledger; the 105 s hold stays as the aggregate gate on the non-drawn suite's time (or goes, per owner question 2), and crowd's and viewer's pinned targets gate those two tests. Its 120 s on the build host is unchanged.
- **D-CBCY4M2MH23FPM7A.**
  - Decision: "measured … by the standing frame scenario and the bench" becomes "by the standing frame scenario and the world scenario".
  - Consequences: `load_overruns` and `missed_ticks` are `world` figures, not suite assertions, and B-LCRKFUSRH743OFQ5's "the cost" sentence goes.
  - Decision, the allocator sentence (R2-11): "A counting-allocator test holds steady play to no heap growth" becomes "Counting-allocator tests hold the sim and generation threads to no allocation in steady play; the network runtime's live bytes are a `world` figure".
- **D-RST3TMLDWCF77PJZ.**
  - Why: the tests no longer measure the game's timing. Optimising the packages under test keeps the suite fast, and its coarse CPU limits lean on it.
  - Consequences: the release-only bounds are held in the measured `world` scenario, not "the release world run".
- **D-N7G7P7MV55V2NHX2.** A breach or regression found after a unit closed, and confirmed by a second valid run on the same commit against the same references, is a performance backlog item the lead files, naming the commit or range; the breach's first run stays recorded as failed meanwhile. A unit claiming a performance effect evidences it with the smallest existing measured run that answers it (AGENTS.md).
- **D-NQZOY45L24TQMRQ7** (R2-11). Its Decision says "The counting-allocator test asserts … no net growth on the network runtime". It becomes: the sim and generation threads are held to no allocation, the seat reuse to none, the fetch stage's free is asserted on the thread that does it, and the network runtime's live bytes are a `world` figure compared run to run, because no event orders quinn's frees (a join's endpoint alone holds a receive buffer of 3,014,656 bytes with GRO, 47,104 without).

It supersedes nothing and touches no cornerstone. It leans on D-276Z5EFVMZJ73CIW (per-build determinism) for the simulated-time proxies, and keeps D-PSG42SGCEEZ762OS's allocation tests. D-PSG42SGCEEZ762OS allows third-party allocation as "a named, measured exception", and a `world` figure is that measurement, so the chain through D-NQZOY45L24TQMRQ7's amendment reads true.

## task/suite-stamp (U-2RO7LTGYAKJ2YYUK)

Kept as it is.
- **It owns** the whole suite's 120 s on the build host, judged by a measured run (the governor, the 7 % share, the wait for quiet, void verdicts). This design changes none of that, and criterion 5's 120 s part defers to it (owner question 5).
- **This slice removes** the tests whose wall bounds fail or void its runs.
- **Its open step stays the owner's:** done; the measuring host runs on performance, and judged runs exist there since 2026-12-23.
- **The one overlap:** `suite-times` prints beside its verdict in test.sh.
- **What this means for closing this slice** (C4). A judged run counts only with the measuring host's governor as D-4DCUEZRCVRYPM5K4 asks, so any quiet timing evidence, suite-stamp's or this slice's own, waits on that owner step. And a suite-stamp run taken before this slice's last merge says nothing about the changed suite. So under owner question 5's recommended answer the slice closes on its loaded correctness runs with the 120 s judgement still pending, owned by suite-stamp's first judged run of main after this slice's merges, and the slice's close says so. A miss found then depends on which run it is (C4b). If that run is also deb15's first counted run, the owner's standing review applies: D-RU5OXNOXJ2EKDEIZ's Consequences make the new build host's first measured run its baseline and a miss there the owner's call, and suite-stamp holds the owner's keep-then-review answer (120 s kept, reviewed after the first counted run on deb15). Otherwise D-4DCUEZRCVRYPM5K4's standing rule applies: tests made cheaper or moved, not the budget raised. The other answers hold the slice open until a judged run of the final suite exists.

## slice/limits (U-X5SCOV2KF2G6VDXU)

Not reached into (R1-15, R1-17):
- `players_limit` stays as it is.
- trials.json stays the home of the budgets.
- The trials' runs are unchanged.

`scenarios` reads trials.json's `budgets`, and the server's figures are added there. That one change is agreed with limits as a line in its STATE (Harvest).

## Alternatives considered

- **Keep the wall bounds but judge them only on a measured run.** That is option 1 of drive-calls/2026-12-10-world-bounds. It keeps the bounds in a debug build on the build host, which isn't the reference machine. The owner reframed away from it.
- **Raise every bound for headroom.** A 2× guard already flaked (`STEP_LIMIT`), and a loose wall bound proves nothing either way.
- **A stepped sim clock for tests.** This is the most deterministic option, but it changes the runtime: the sim, the network and the generation threads would all have to agree on a fake clock. Kept as a backlog candidate if a count proxy flakes.
- **One `world` test with every phase.** That was pass 1. It is too heavy for the suite and contaminates its figures (R1-1).
- **Out-of-process headless players in measure mode.** This removes the in-process allocator and runtime sharing, but not the CPU sharing, and it costs a new client mode. The viewer-plus-light-crowd shape gets most of the benefit.
- **A measured run per merge.** That was pass 1. It is out at this drive's rate (R1-4).
- **Comparing with the previous run only.** That lets a 10 % slide a merge pass forever (R1-11).
- **Dropping CI's 105 s hold.** This leaves nothing per merge on the suite's aggregate time between rare judged runs; crowd's and viewer's targets hold only those two tests (R1-12, C4).
- **A rolling target for crowd and viewer** (pass 3). It ratchets up with every merge that adds under half the time, so it misses the slow runaway (C4). A pinned target with the rolling median shown beside it replaces it.
- **Whole-phase rate ceilings as an invariant** (pass 3). The pacer charges after it sends, lets a grain's answers go at once, trues up later, and a phase drains nothing, so bytes over a phase are not bounded by rate × elapsed (C4). Kept only as owner question 7's option keep-phase, as an empirical bound.

## Risks

- **A proxy is less deterministic than it looks.** This applies to `stalled_walking` (it flaked, and moved to **M**), the build accounting's denial set and the input margin, and the coarse debug CPU limits are host-dependent by nature; Approach 1 names them as empirical exceptions. If one flakes, it moves to **M**; it doesn't gain slack.
- **The pacer smoke check is weaker than it looks** (C4b). A slow bypass, delayed by the scheduler, generation or transport, can pass a lower bound, and a bound derived too loosely passes one easily. It is named a smoke check, its bound is derived rather than tuned, and if no useful bound derives it falls back to a charge-count invariant or to the owner.
- **`load_fetched` drifts from the stage.** If a later change puts an `.await` inside the section or frees the scratch elsewhere, the thread test no longer covers the join. The function's doc says it must stay synchronous, and the stage calls it as its only body between reading the frame and returning.
- **CI's runner times are noisy for the crowd and viewer gate.** The pinned target at 1.5 × the prototype's time leaves room for it; if it flakes, the target is raised in a reviewed commit with the reason, and it doesn't become a rerun.
- **The cap delays attribution and finalize.** A day's bisect takes about five midpoints, so attribution can take two or three days, and a unit's own measured run can wait a day. The lead orders units' claims first; if the delay bites, the owner raises the cap (question 6).
- **`DECLINE_PATIENCE` fires on a starved runner.** It is a constant in core, so it moves to the content if it does.
- **The daily run is skipped** (the lock busy past the quiet-wait, or the cap reached). The next day's run covers the range, since the cursors did not move, and the overarching review sees how far main's head is past each scenario's cursor.
- **Budgets go unguarded between steps.** `world::crowd` and `world::viewer` carry the release-only asserts until step 6 judges the same budgets, so they hold whenever `world` is deployed, as today (R2-9). Step 6 left the roof's rates to no measured run, as the scenario had no roof phase; task/roof-phase (U-OA7MLCV5IOAJXYP6) added one at the owner's call, and `roof.<link>.burst|steady` are judged in `scenario::world` (PLAN, risks).

## Open questions for the owner

Recommended option first, each with its reason. The sheet (drive-calls/2026-12-10-test-shape) asks these seven and, first, whether to accept the draft decision as pass 4 corrected it, with these answers folded in: criteria 1, 2 and 5 are reworded to match the answers to questions 5 and 7 (C4).

1. **Where the scenario results live.**
   - (a, recommended) A `scenarios/` folder in the dert shelf (LAN Gitea, already pushed and kept in sync). It is private, needs no exception to the push rule, and keeps the machine's name out of the public repo (D-RU5OXNOXJ2EKDEIZ, D-ZPKOLVF6FK4D3ZIK). Each run is its own immutable entry with its report, stamp and logs, never an overwritten latest report (C4).
   - (b) An orphan `results` branch on origin. It is closer to the code, but shares no history with it, and needs an exception to the both-remotes push rule (R1-23).
2. **CI's 105 s hold.**
   - (a, recommended) Keep it as the aggregate gate on the non-drawn suite's time at every merge; crowd's and viewer's pinned targets gate those two tests alone (C4). It sat at 77 to 80 s in the three CI runs this design read (48545518480, 48542600823, 48535547901).
   - (b) Drop it, and rely on the ledger, the summary and the two tests' targets.
3. **What a regression does** (C4).
   - (a, recommended) Only valid runs count; a void rerun confirms and clears nothing. A **budget breach** in a valid run is recorded failed at once; a second valid run on the same commit confirms it before a backlog item and a bisect. A **relative regression** is flagged, repeated on the same commit against the same frozen references, and filed if the repeat flags it too. The count allowance of 1 is for the comparison only: one missed tick is still a breach. A threshold that fails runs on a shared machine on one noisy reading brings the reruns back.
   - (b, new) A confirmed relative regression fails the run as a breach does: flagged, repeated against the same references, and recorded failed if the repeat flags it too. Stricter, at the cost of a rerun per flag before any record changes.
   - (c) Any flagged regression fails the run at once, unconfirmed.
4. **The debug thread-CPU limits** (R2-6, C4).
   - (a, recommended) Keep the tick's, generation's and the per-edit share, each at `max(today, 3 × worst)`, per call site; drop the pump's, whose work per call follows scheduling. These are coarse empirical guards against gross regressions, not portable performance guarantees: thread CPU still follows the host's speed, and "never flaked" is not proof of host independence. They are provisional until step 4a's figures from deb15 under load are in; a loaded figure past a third of a limit raises that limit by the same rule. With today's figures that changes almost nothing:

     | Limit | Today | Worst recorded statistic | 3 × it | Result |
     |---|---|---|---|---|
     | tick busy, thread CPU | 33.3 ms (the tick period, support/mod.rs:1050-1052) | 424 µs, p99 of a tick's thread CPU, debug | 1.3 ms | 33.3 ms |
     | generation work, thread CPU | 100 ms | 224 µs, p99 of a job's thread CPU, debug | 0.67 ms | 100 ms |
     | per-edit share (desk) | 1.39 ms | 0.52 ms, the mean per edit over a batch of 64 (tick thread CPU above idle; world.rs:582-613), optimised packages, as D-RST3TMLDWCF77PJZ records it | 1.56 ms | 1.56 ms |
     | pump, thread CPU | 16.7 ms | 1,184 µs, p99 of a pump call's thread CPU, debug | 3.6 ms | dropped |

     Sources: the p99s by rg over CI runs 48535547901, 48542600823 and 48545518480 and the baseline suite run on the build host; the per-edit mean from D-RST3TMLDWCF77PJZ. Plain 3 × the statistic would tighten the tick 25-fold and bring back sensitivity to SMT, frequency and steal.
   - (b) Drop these debug CPU limits. The suite's other timing checks (hang guards, the `guard` lower bounds, CI's time gates) remain.
5. **Rewording criterion 5** (the lead edits it on main; C4).
   - (a, recommended) "Implementation reviewed by a fresh reviewer, its Must and Should findings fixed; CI green; three whole-suite runs on the build host under other sessions' load pass with no rerun; the final suite's 120 s is judged by task/suite-stamp's first measured run of main after this slice's merges." The loaded runs test robustness, not the time budget; D-4DCUEZRCVRYPM5K4 judges 120 s only on a quiet, locked, stamped run. Disclosed: the slice can close with that timing judgement still pending ("task/suite-stamp" above). If that run is also deb15's first counted run and misses 120 s, the owner's existing review applies (D-RU5OXNOXJ2EKDEIZ; suite-stamp's keep-then-review); otherwise the standing rule is to make tests cheaper or move them (C4b).
   - (b, new) The same wording, but the slice stays open until that suite-stamp run exists. It waits on the owner's deb15-powersave step.
   - (c) Loaded correctness runs, plus a quiet, locked, measured run of the final suite owned by this slice. This changes the criterion too (no loaded run is asked to fit 120 s), and it also waits on the powersave step.

6. **The measured run's cadence** (R2-7, C4). It spends the shared reference machine.
   - (a, recommended) One scheduled run a day on main's head by a timer on the build host, plus on demand (a unit's performance claim, a risky merge), capped at 4 runs a day of `scenarios` or `scenario-world`, with units' claims, confirming reruns and bisect midpoints counted, and void attempts counted once they held the reference machine's lock. Coverage is kept per scenario, from its last valid main-line measurement; void, branch and bisect runs never advance it (C4b). The day is skipped only when no void retry or confirmation is outstanding and every commit since each scenario's cursor changed only `.work/` records or Markdown docs outside `content/`; sources, root `Cargo.toml`, `Cargo.lock`, build config, asset pins, `.github/`, `.githooks/` and `.claude/` all count. A unit's narrow claim uses the smallest existing measured run that answers it (`scenario-world`, a frame run, a trial). Costs: a scheduled run and its confirmation take half the day's allowance; bisecting a day's 27 merges takes about five midpoints, so attribution can span two or three days; a unit's finalize can wait a day for its run. Four is a resource choice, not a measured optimum. At 27 merges a day, per merge or "whenever free" would hold the machine most of the day.
   - (b) Only on demand.
   - (c) More often, with a higher cap.
7. **The stream-rate ceilings** (R2-5, C4). Pass 3 recommended keeping them over a whole phase as an invariant; the code does not support that ("Rate ceilings leave the suite").
   - (a, recommended, new) A timing-based integration smoke check of the pacer in the suite: the low-rate stream, between matched start and end reads, took no less than a bound derived from pacer.rs's grain, rounding and wire correction (**K** `guard`), with the pacer's arithmetic held by its synthetic-time unit tests. It is not proof that every answer goes through the pacer: a slow bypass can pass it, and load that keeps it from failing falsely also weakens it (C4b). If no useful bound derives, it becomes a charge-count invariant or comes back to the owner, never empirical slack. Every wire-rate ceiling, whole-phase and peak, is a `world` figure. Criteria 1 and 2 are reworded only to name what they already meant: criterion 1's "(no wall-clock bound)" becomes "(no wall-clock bound but hang guards and lower bounds on timers the code owns)", and criterion 2's end becomes "rg finds no wall-clock assertion left in the suite outside its hang guards and its lower bounds on timers the code owns". cache.rs:406's patience was such a bound already.
   - (b) Keep an empirical whole-phase ceiling in the suite, with its interval's boundaries and allowances for data outstanding at the start, one answer's size, the timer's grain and the tick traffic stated, and its residual host sensitivity accepted. Criteria 1 and 2 are reworded to name it as an exception.
   - (c) Move them all to `world`, keep criterion 2 as it is, and let the pacer's unit tests hold its arithmetic alone, with no integration check that answers go through it.

## Review 1: where each finding is answered

| Finding | Resolution | Where |
|---|---|---|
| R1-1 Must: `world` too big and contaminated | Split into `world::crowd` (8 at 40 × 24) and `world::viewer` (1 at full view) by default; measure mode takes per-client figures from the viewer; no target until a prototype runs on CI | Shared scenarios, `support::world` |
| R1-2 Must: inputs 30 ticks ahead refused | Stamp at `lead − 1` read from the welcome; a margin, said so | Inventory, world.rs, `a_pushed_back_client_s_inputs_…` |
| R1-3 Must: allocation proxies unbuildable | Pass 2's size-keyed count is replaced in pass 3 (R2-1): the fetch stage's free asserted on its own thread; network byte totals become figures | "How a count stays deterministic"; allocation rows |
| R1-4 Must: per-merge run unworkable | A daily run on main's head and on demand, capped (pass 3, R2-7), runtime commits only; bisect over the range; a perf backlog item owns it; D-N7G7 amended | The measured run, When and Ownership; Draft decision, Amends |
| R1-5 bounds misfiled | Rate ceilings **M** `world` since pass 4 (pass 3 kept them **K** over a whole phase; C4), with the pacer's lower bound **K** `guard` in the suite; `kbit_over_ticks` dropped; link's rate line removed in pass 3 (R2-14) | "Rate ceilings leave the suite" |
| R1-6 leaky check | `Wall` newtype; scoped `rg`; tokio and C patterns; `synthetic` marker | The rule for wall time |
| R1-7 missing rows | STOP_WAIT_MS, prune-builds-test, leave-and-join, product timers, residency.rs:472, link `ended.age` | Inventory (rows and the product timers table) |
| R1-8 lost coverage | Walk 300 ticks from chunk edges, ratio kept; build accounting with an allowed set; the viewer keeps the six-chunk walk and all assertions | world.rs rows; `world::viewer` |
| R1-9 phases don't compose | Roof kept (at 128 m its property is gone); gather before build; link and capacities parameters; a merged/kept column; phases return checks | world.rs table; `support::world` rules |
| R1-10 CPU limits unmeasured | Limits re-set at 3 × the recorded worst; the pump's debug limit dropped | Tick split; owner question 4 |
| R1-11 creep and noise | Median of 5 plus a pinned anchor; fixed shares (pass 3 cut the MAD term and added a confirming rerun, R2-8); 1,000 samples for p99, else p95 | The measured run, Comparing; Measure mode |
| R1-12 no per-merge time gate | 105 s kept as the tripwire; test-seconds against main's median of 5 | Growth visibility; CI; owner question 2 |
| R1-13 no mechanical check of the add-a-test rule | The ledger, enforced by support's start functions at run time | The ledger of server tests |
| R1-14 decision form and amendments | `read_if` and refs added; "how" moved out; D-RST3, D-N7G7 and D-CBCY's Decision amended; D-4DCU conditional | Draft decision |
| R1-15 plan order, size, criterion 5, limits | The check's temporary allowlist; the proxies split in three (step 4a to 4c); the rule, ledger and summary right after step 2; criterion 5 reworded as a question; limits untouched | PLAN; owner question 5; slice/limits |
| R1-16 hang guard | Progress in the panic; a `world` override at 300 s; priority revisited | The rule for wall time; CI |
| R1-17 players trial | Kept as is | Inventory; slice/limits |
| R1-18 frame's two modes and drawn accretion | Said plainly; the drawn evidence inventoried; folding filed as backlog | `frame`; Inventory, Elsewhere; Harvest |
| R1-19 to R1-25 Nits | 105 versus 120 corrected; the merge arithmetic listed; live per-connection counters; synthetic `std` instants; dert shelf recommended, and the orphan branch's push-rule exception named; the terrain counter named as new; "sized for 8, tested with 2" quoted | Problem; `support::world`; the rate section; Inventory; owner question 1; terrain row; Measure mode |

## Review 2: where each finding is answered

| Finding | Resolution | Where |
|---|---|---|
| R2-1 Must: no size threshold works (a join's endpoint buffer is 3,014,656 bytes with GRO, 47,104 without) | Size-keyed count dropped. The fetch stage's parse, verify, place and free run with no `.await` (client.rs:326-347), so on one thread: moved into `load_fetched` and held by the thread's own live bytes (**K**). Both network-heap tests' byte bounds become `report` lines and `world` figures. The learning names the endpoint buffer as 48548226154's cause | "How a count stays deterministic"; allocation rows; PLAN 4b; Harvest |
| R2-2 phases unbounded | `phase.<name>.seconds` per phase; crowd and viewer gated on CI, at a pinned target since pass 4 (C4), the median of 5 shown; the split rule into a sibling `world::*` test with a ledger line | `support::world` rules; Growth visibility |
| R2-3 ledger breaks the bundle; seed busywork | `include_str!`; keys `<CARGO_CRATE_NAME>::<test path>`; seed grandfathered without reasons; ignored tests included | The ledger |
| R2-4 product wall stats leak | `busy_wall`, `lateness`, `uptime`, `.age`, `kbit_per_s` in the check's patterns; every src `*.rs` from its `#[cfg(test)]` line | The rule for wall time |
| R2-5 ceilings at 20 ms; criterion 2 | Pass 3: ceilings over a whole phase **K**; pass 4 moved them to **M** with a pacer lower bound in the suite (C4); 20 ms and 500 ms peaks **M** `world`; owner question 7 with criterion 2's rewording | "When a rate ceiling stays"; world.rs rows; question 7 |
| R2-6 CPU limits 25 times tighter | `max(today, 3 × worst)` per call site; the numbers in question 4 | Tick split; rows; question 4 |
| R2-7 cadence | A daily systemd user timer on the build host, on demand, a cap of 4 a day; owner question 6 | The measured run, When; question 6 |
| R2-8 MAD on 5 | MAD cut; fixed shares; absolute allowance for zero counts; a confirming rerun before filing or bisecting; filed once | The measured run, Comparing |
| R2-9 release bounds gap | crowd and viewer carry the release-only asserts until step 6; "hold when `world` is deployed" | `support::world` rules; Risks; PLAN 5 |
| R2-10 refs at step 1 | Step 1's refs resolve today; each step adds its own; step 7 checks all | Draft decision |
| R2-11 D-NQZOY amendment | A fifth amendment; D-CBCY's allocator sentence amended | Draft decision, Amends |
| R2-12 two questions, numbers | Questions 6 and 7 added; question 4 has its table | Open questions |
| R2-13 timers at the guard | 30 s, set in `start_server_on` before the test's `change` | Product timers |
| R2-14 link.rs:62 duplicate | **R** | Rate section; link row |
| R2-15 a hang still hides later phases | Said, beside D-LBWFFPODJ6TRMWGB | `support::world` rules |
| R2-16 progress argument | A second form, `pump_until_with`, for the long waits only; step 2 counts the sites | The rule for wall time |
| R2-17 `scenarios` is drawn | Listed as drawn; `scenario-world` runs `world` alone, undrawn | The measured run |
| R2-18 join is one sample | Judged against budget, printed, not flagged | Measure mode; Comparing |
| R2-19 drive-log copies | Cut; the review reads the CI summaries | Growth visibility |

**Cuts taken** (review 2, Over-engineering): the MAD term; "whenever the lock is free"; the drive log's per-merge growth lines and measured/pending marks; the bulk ledger reasons; the size-keyed counter. **Kept**: test-seconds against main's median of 5, because crowd's and viewer's median lines need those 5 junit files anyway and the line is shown, not gated; and, as the review advised, `Wall`, the ledger, the wall check with its allowlist, the crowd/viewer split and `scenarios judge|record` with an anchor.

## Pass 4

Pass 4 answers an independent, read-only check of the owner sheet's recommendations (2026-12-10, drive-calls/2026-12-10-test-shape; the check's verdict file, test-shape.verdict.md, was scratch). It agreed with 1 recommendation, agreed with changes to 6 and disagreed with 1. Each point was verified against the code and records it cites before it was taken; all held, and none was rejected. Marked "(C4)" where it lands.

| Check point | What changed | Where |
|---|---|---|
| decision: "holds on any host" overstated | Approach 1 and the draft decision name the empirical exceptions (coarse CPU limits, the input margin, the proxies that may flake, CI's time gates); the title no longer claims "only what holds on any host"; **K**'s definition says so | Approach; Inventory, fates; Draft decision |
| decision: shared-test target drifts | The crowd and viewer targets are pinned, changed only in review with a reason; the rolling median is shown, not gating | `support::world` rules; Growth visibility; Risks; Alternatives |
| decision: "scenarios share the suite's setup" | Qualified: `world` shares it; `frame`'s correctness checks stay separate code | Draft decision |
| decision: acceptance and criteria | The decision question is accepted with the other answers folded in; criteria 1, 2 and 5 reworded per questions 5 and 7; heap growth as measured evidence and post-merge breach detection disclosed | Open questions; Draft decision, Consequences |
| results-store: agree | Each run an immutable entry with report, stamp and logs; void runs recorded as void | The measured run, Recording; question 1 |
| ci-105: framing | "The only thing holding time" replaced by "the aggregate non-drawn suite-time gate; the shared-test targets constrain single tests"; the reliability claim bounded to the three runs read | Approach; CI; Draft decision, Amends; question 2 |
| regression: void, breach, references | Void confirms and clears nothing; a valid breach is recorded failed at once and confirmed only for escalation; the count allowance is for comparison, never the budget; references frozen for the confirming run; option "a confirmed relative regression fails" added | The measured run, Judging, Comparing, Confirming; D-N7G7 amendment; question 3 |
| cpu-limits: labels | Each statistic labelled (three p99s and one batch mean from D-RST3TMLDWCF77PJZ); the limits are provisional coarse guards pending step 4a's loaded figures; option b renamed "drop these debug CPU limits" | Question 4 |
| criterion-5: options | Option b relabelled (it changes the criterion too); option "stay open for suite-stamp's run" added; the slice's close with the timing pending disclosed, and the dependency on the owner's powersave step named | task/suite-stamp; question 5 |
| cadence: cap, skip, smallest run | The cap names what it covers and how void attempts count; its cost to bisects (about five midpoints a day's range) and to finalize stated; the skip rule is by exclusion, so `Cargo.toml`, `Cargo.lock`, build config and asset pins count; a narrow claim uses the smallest existing measured run (AGENTS.md) | The measured run, When and Ownership; Growth visibility, the rule; Risks; question 6 |
| rate-ceilings: disagree | Pass 3's invariant withdrawn (pass 4b recast the lower bound; see below), and its catch-up account corrected (`charge` uses `due.max(now)`); the recommendation is now a pacer lower bound in the suite (**K** `guard`) with every wire-rate ceiling a `world` figure; the empirical whole-phase ceiling stays as an option with its conditions | "Rate ceilings leave the suite"; world.rs rows; Counts; question 7 |

### Pass 4b

A second check of the sheet, after pass 4 (2026-12-10; same verdict file, scratch): 4 agree, 4 agree with changes, 0 disagree. Each point was verified against the code and records before it was taken: world.rs:501-505 starts the clock after the wants, `time_of` truncates to whole microseconds (pacer.rs:41-44), D-RU5OXNOXJ2EKDEIZ's Consequences make a miss on the new build host's first measured run the owner's call, suite-stamp's STATE holds keep-then-review, and pass 4's exclusion list did include `.github/` and `.githooks/`. All held. Marked "(C4b)".

| Check point | What changed | Where |
|---|---|---|
| decision: no durable claim for the pacer check | Approach 1 and the `guard` marker no longer list the pacer as a bound load only makes safer; the decision makes no claim about it | Approach; the rule for wall time; Draft decision unchanged |
| criterion-5: owner qualification | A miss on deb15's first counted run goes to the owner's existing review (D-RU5O, keep-then-review); only otherwise is the standing rule applied | task/suite-stamp; question 5 |
| cadence: coverage cursor | Coverage per scenario from its last valid main-line measurement; void, branch and bisect runs never advance it; outstanding void retries and confirmations override the skip | The measured run, When and Ownership; Growth visibility, Review; Risks; question 6 |
| cadence: exclusion predicate | Narrowed to `.work/` and Markdown outside `content/`; `.github/`, `.githooks/` and `.claude/` now count | The measured run, When; question 6 |
| rate-ceilings: bound and claim | Named a timing-based integration smoke check, not proof; matched start and end reads with byte accounting; the bound derived from the grain, rounding and wire correction; `elapsed > 2 × WINDOW` replaced by it, not relabelled; fallback to a charge-count invariant or the owner, never empirical slack | "Rate ceilings leave the suite"; world.rs row; Risks; question 7 |
