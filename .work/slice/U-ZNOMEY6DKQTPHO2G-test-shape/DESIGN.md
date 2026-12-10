# Design

Pass 2. Pass 1 (5bb914d8) was reviewed in review-design-1.md: 4 Must, 14 Should, 7 Nit. Each finding is answered where it lands, marked like "(R1-1)", and the table at the end lists them all.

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

1. **The suite asserts only host-independent things:**
   - counts read after an event the code emits;
   - outcomes in simulated time;
   - thread CPU time held to coarse limits set from measured figures;
   - rate ceilings over a whole phase, the one wall bound kept, and only with the owner's agreement (owner question 7).

   Every other wall read is either a hang guard or a printed figure. Durations that helpers return, and the product's own wall statistics, are a type that can't be compared, so the compiler refuses an assertion on them, and a check refuses raw clock reads in every test (R1-6, R2-4).
2. **Performance is judged in measured scenarios on the reference machine.** `world` (the server, headless players and one full-view viewer) and `frame` (the drawn client) are run by one command, judged against the budgets, recorded, and compared with a rolling baseline. They run once a day on main's head and on demand, capped, not per merge (R2-7). A regression is bisected over the commits in its range and owned by a performance backlog item (R1-4).
3. **The suite shares setup.** `support::world` is the eight-player setup, written once, behind two suite tests (`world::crowd`, `world::viewer`) and the measured scenario. A feature adds a phase or a step, which gives it a check and a figure from the same lines. Each phase reports its own seconds, and the two tests hold a time target on CI, so the runaway can't move into one long test (R2-2).
4. **Growth is held mechanically.**
   - A ledger, compiled into the tests, lists every test that starts a server or a scripted client, and support's start functions refuse a test missing from it. A new one shows in the merge diff with its reason (R1-13, R2-3).
   - Each merge also shows the slowest tests, the phases' times and the tests added and removed.
   - CI keeps its 105 s hold as the per-merge tripwire on time (R1-12).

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

  Each hit must be in support's helpers or on a line marked `// wall: guard`, `pace`, `ceiling` or `synthetic`:

  | Marker | What it marks |
  |---|---|
  | `guard` | a wait limit, or a lower bound on a timer the code owns (a timer never fires early) |
  | `pace` | a sleep that only spaces frames or ticks and decides no outcome |
  | `ceiling` | an upper bound on a rate over a whole phase (see below) |
  | `synthetic` | an `Instant::now()` used only as the origin of synthetic instants |

  Until steps 4 and 5 remove them, the known outcome-deciding windows are listed in `.config/wall-windows.txt`, which the check accepts. Criterion 2 includes that list being empty (R1-15).

### When a rate ceiling stays in the suite (R1-5, R2-5)

Pass 2 said load can only lower a paced rate. That holds over a long span, not over 20 ms:
- The pacer forgets quiet time only when nothing waits: `pacer.rest` is called under `if !paying` (server/src/session.rs:293-297). A session task starved while answers wait comes back with `due` in the past and sends back to back until it has caught up.
- quinn's driver can flush in one go what paced writes left in its send buffers.
- The burst peak is sampled on 20 ms windows (world.rs:55 `SAMPLE_EVERY`) against 8,000 kbit/s (world.rs:52). A 100 ms stall and its catch-up can put several windows' bytes into one.

No burst failure is recorded, so this is a risk, not an observed flake. But it is a host dependence, so:
- **In the suite**, a ceiling is judged over a whole phase: the bytes the phase sent over its elapsed time, against the steady or burst rate. A catch-up only returns bytes that a stall held back, so over the phase it can't raise the total, and the rate can only fall with load: the pacer owes no more than its rate times the elapsed time (pacer.rs:147 for the idle case), and a missed tick sends nothing (stats.rs:128). These stay **K**, marked `// wall: ceiling`. They are the integration check that answers go through the pacer at all.
- **The 20 ms peak** is a `world` figure in measure mode (**M**), where it is judged on the reference machine.
- Pass 1's `kbit_over_ticks` proxy stays dropped: dividing by ticks run would raise the rate on a host that misses ticks.

That still leaves wall time in the suite, which the owner's direction and criterion 2 ("rg finds no wall-clock assertion left in the suite outside its process guards") exclude. So it is owner question 7, recommended kept, with criterion 2 reworded to name it. If the owner says no, these rows become **M** `world` and the suite keeps no rate check; the pacer's own unit tests then hold its arithmetic.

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
- **K**: kept as it is, because it is already host-independent: thread CPU, a count read after an event, or a bound that load can only make safer.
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
| `clients_agree_on_every_chunk_after_edits_on_a_clean_link`, `…_lossy_link` (`Scenario::finish`, :230) | tick budget; `generation_work.count == jobs`; `work_p99 <= GENERATION_WORK_P99_LIMIT` (thread CPU); `peak_kbit <= BURST` on 20 ms windows; `steady <= STEADY` over 1 s | edits reach every client, and their costs | tick split; count **K**; work p99 **K** debug at `max(today, 3 × worst)`: today 100 ms, worst p99 in the logs 224 µs, so it stays 100 ms; release **M** `world` (build); the 20 ms peak **M** `world`, steady and burst over the whole run **K** `ceiling` (R2-5) | kept |
| `a_client_that_asks_faster_…`, `a_pushed_back_client_is_served_…`, `edited_chunks_are_served_through_fewer_buffers_…`, `a_client_that_leaves_while_pushed_back_frees_its_seat` | counts; waits | pushback | **K**; **G** | kept (capacities differ from `world`'s) |
| `a_pushed_back_client_s_inputs_arrive_in_time_and_its_builds_apply` (:375-415) | `inputs_late == 0` with inputs 4 ticks ahead; `inputs_refused == 0` | inputs don't queue behind chunk answers | **K** with a margin (R1-2): stamp at `lead − 1`, with the lead read from the welcome (`view().input_lead_ticks`, 15 in content/local/server.libsonnet:37, as walk.rs:155 reads it), which is 14 ticks, about 470 ms. Both counts stay 0. This is a margin, not host independence: a loopback delay past 14 ticks is the starvation the test exists to catch. | kept |
| `a_full_outbox_drops_datagrams_…` | waits | digests repair | **G** | kept |
| `leaving_while_answers_wait_for_inbox_buffers_leaks_none` (:474) | a 150 ms sleep so the inbox fills | race setup | **P**: pump until the server's `want_pushbacks` rises, or the counter of answers waiting on inbox buffers if that is the one that moves (step 4c names it) | kept |
| `a_low_stream_rate_holds_…` (:510, :520) | peak ≤ 1.5 × 300 kbit/s on 500 ms wall windows; `elapsed > 2 × WINDOW` | the content's stream rate | peak over the whole stream against 1.5 × 300 kbit/s **K** `ceiling`, the 500 ms windows' peak **M** `world` (R1-5, R2-5); `elapsed` is a lower bound that load only lengthens, so **K** `guard` | kept |
| `a_client_past_its_limit_is_refused_…` | counts | per-client limit | **K** | kept |
| `an_edit_costs_the_tick_no_more_than_its_share_of_the_budget` (:585, :601) | (busy_cpu delta − idle mean × ticks) / 64 ≤ limit / desk rate; a 2 s sleep for idle ticks | per-edit cost | **K** thread CPU at `max(today, 3 × worst)`: today 1.39 ms against 0.52 ms measured, so 1.56 ms, a little looser (D-RST3TMLDWCF77PJZ, R1-10, R2-6); the sleep becomes **P**: 60 idle ticks counted; release **M** `world` (desk) | kept |
| `a_tick_full_of_edits_to_fresh_chunks_holds_the_budget` (:635) | tick budget | the desk's cap of 24 (D-6SOY4R5SXJMLFWWL) | tick split; release **M** `world` (desk), where B-5MJ655G37MPYXPNP's figure lives | kept |
| `roof::a_roof_above_…_lights_it_again`, `roof::the_roof_is_known_on_a_lossy_link_by_its_digests` (:690, :804-815) | settled = 40 unchanged frames of 5 ms; `roof_bytes × 8 / took` ≤ burst; steady ≤ 256 over 1 s; tick budget; `column_refetches == 0`, `column_edits_applied == edits_applied` | light under a roof above the followed volume (27 chunks), which is never sent | settle **P**: settled when `column_edits_applied == edits_applied` and the client's applied light version equals the server's; `roof_bytes × 8 / took` is already over the whole roof, **K** `ceiling`; steady over the phase **K** `ceiling`; tick split; counts **K** | kept. At 128 m the roof would be inside the view and the property gone (R1-9). |
| `eight_walking_players_hold_the_tick_budget_and_the_steady_rate` (:845-906) | a 10 s wall walk; `mean_walked >= 12 m`; tick budget; steady ≤ 256; `inputs_refused == 0`; `stalled_walking == 0` | walking into ground that wasn't held, at scale | walk span **P**: 300 ticks counted, the same span in simulated time, with walkers starting at a chunk edge. Mean metres over the ticks walked ≥ the test's own ratio, 12 m in 300 ticks, not a speed per input (R1-8). Steady over the 300 ticks' elapsed time **K** `ceiling` (R2-5); `inputs_refused` and `stalled_walking` **K** (the sim waits for loads, D-EPAZAW7B2F6GAWUE, so stalls follow ticks; if it flakes it moves to **M**). Tick split. | merged → `world::crowd` (walk) |
| `eight_players_opening_their_view_distances_at_once_keep_the_tick_rate` (:914) | waits; tick budget | eight views opening at once, at 40 × 24 | **G**; tick split | merged → `world::crowd` (open) |
| `a_join_among_seven_idle_players_misses_no_tick` (:961-1012) | `join_and_open` waits (the CI abort); tick budget | a join doesn't stall the others | **G**; tick split. Review 5's rename request is settled: the phase is named for what it holds. | merged → `world::crowd` (join) |
| `eight_players_join_within_the_budget_as_strangers_and_as_known_players` (:1550) | slowest join ≤ `JOIN_LIMIT` 5 s (wall); `sessions_started == 16` | join to playable | join time **M** `world` (the viewer's join, one client, as D-CBCY4M2MH23FPM7A states it); `sessions_started` **K**; waits **G** | merged → `world::crowd` (join) |
| `dig::eight_players_building_at_every_tick_hold_the_tick_budget` (:1720-1768) | 8 s wall; `applied × 4 >= sent × 3`; tick budget; busiest ≤ burst | building at scale | span **P**: 240 ticks; **P** the accounting identity, applied + denied + unstored + stalled == sent, with every denial reason in an allowed set and no count fixed per reason (L-IR7E26O44WORR6HL: Unseen spreads from 31 to 158; R1-8); busiest window **M** `world`, the build phase's bytes over its elapsed time **K** `ceiling` (R2-5); tick split | merged → `world::crowd` (build, players gathered first; R1-9) |
| `dig::clients_agree_…_dig_and_build`, `…_on_a_lossy_link` (:1687) | waits; tick budget | edit consistency | **G**; tick split | kept. They fold into `world::crowd` (build) with the link as a parameter only if that phase holds every assertion they hold; step 5 decides and says which. |
| `the_client_view_distance_walked_in_a_straight_line_holds_the_budgets` (:1350-1451) | pump count; pump p99 (thread CPU); `out_of_pages == 0`; tick budget; `peak_kbit` on 20 ms windows; `chunks_wanted <= resident`, `chunks_let_go > 0`; waits; printed filled/near seconds, slowest look, input latency | the client's streaming over a six-chunk walk at the full view distance | counts **K**; pump p99 **R** in debug (a scheduled-late thread pumps more each call, so its CPU follows scheduling; R1-10), release **M** `world` (viewer); the 20 ms peak **M** `world`, the walk's bytes over its elapsed time **K** `ceiling` (R2-5); tick split; waits **G**; prints `report` → **M** | merged → `world::viewer`, with the same six-chunk `look_from` walk and every assertion (R1-8) |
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
| terrain.rs:52 | sleeps 2 × `WANT_LATENCY` so the centre's answer is in flight first | answer ordering | **P**: wait until the conditioner has carried the centre's answer, by the link conditioner's delivered-datagram count, which is a new counter if none exists (step 4c; R1-24), then want the neighbours |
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
| `join_patience_ms` 5000 | content/local/server.libsonnet:6 | a client starved for 5 s mid-join is let go | **G**, raised to 30 s, half of `HANG_GUARD`, so a wait the timer decides ends before the guard (R2-13). `start_server_on` sets it before the test's own `change`, so a patience test (cache.rs:379) keeps its value. |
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
| scripts: `timeout 60` in client-test.sh, ui-test.sh, unit-test.sh, window-ui.sh; env.sh `player_join_seconds=30`, `server_log_address` 10 s; frames.sh 120 s and 240 s; window-play.sh `hold_seconds` | process guards and holds | that a step ends | **G**. window-play's "playable after …" is printed only. |
| CI's Scenarios step: doll-grounded, sky × 4, crowd, pitch, walkers, action, first-person (ci.yml:108-121) | draws and ends clean; shots | evidence of a feature's look | no timing. Their accretion, one visit per feature, is the drawn side of the same problem (R1-18). Folding them into `frame`'s visit as steps with shots is out of scope here and filed as backlog (Harvest). |

### Counts by fate

Counted by `rg` over the table rows. A row can carry more than one fate, so these are rows by mark. "Tick split" rows count under both **M** and **K**.

The inventory has 67 rows.

| Fate | Rows | Notes |
|---|---|---|
| **M**, a figure in a measured scenario | 20 | 5 of them only through the tick split |
| **P**, a proxy in the suite | 11 | |
| **K**, kept, already host-independent | 32 | 5 only through the tick split; 6 rows hold a rate `ceiling` over a phase |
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
| Phases | join (four strangers, four known, the last among seven idle); open (all eight at once); walk (300 ticks from chunk edges, diverging); gather then build (240 ticks); leave | join to playable; the six-chunk straight walk by `look_from` (world.rs:1395); edit drawn | join; open; walk; build; desk (a tick full of fresh-chunk edits at the cap); the viewer's walk and edit drawn |
| Asserts | the **K** and **P** rows above | the same | nothing: it prints `figure` lines |
| Runs | beside `world::viewer` under nextest; own override `terminate-after = 30` (300 s) | beside `world::crowd` | on the reference machine only |

Rules for the code:
- **Phases return checks instead of asserting.** Each test asserts once at its end and names every failed check by phase. A phase whose precondition failed is skipped and named. One failed check no longer hides the rest. A panic still ends the process, though (D-LBWFFPODJ6TRMWGB: the panic hook aborts): a wait that reaches `HANG_GUARD`, an `expect`, or a panic in the code under test. So a phase that hangs still hides every later phase, and the guard's message names the phase it was in (R2-15).
- **Parameters.** The link conditions and the capacities are parameters of `support::world`, so a lossy or pushed-back variant is the same scenario, not a reason for a new one.
- **Time per phase** (R2-2). Each phase `report`s `phase.<name>.seconds`, and `suite-times` prints crowd's and viewer's phases at every merge. A phase that grows shows by name.
- **Time targets, gated.** Step 5's prototype runs on CI, and each of the two tests gets a target from it: 1.5 × the median of main's last 5 CI runs once 5 exist, the prototype's own time × 1.5 until then. `suite-times` fails CI's summary step when either test is over its target. It is the one time gate on a single test, and it exists because these two are where features accrete.
- **The split rule.** A phase that would take its test past its target doesn't go in. It goes into a sibling test, `world::<name>`, that runs the same `support::world` setup with another parameter set, and that sibling is a ledger line with its reason ("crowd is at its target"). The setup stays one; only the serial chain is cut.
- **Release bounds until step 6** (R2-9). `world::crowd` and `world::viewer` carry the release-only asserts of the tests they replace under `cfg!(not(debug_assertions))`: the 8 ms tick p99, the four remesh frames, the pump's release p99 and `JOIN_LIMIT`. They hold when `world` is deployed, as they do today, and step 6 removes them once `scenarios judge` holds the same budgets.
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

**Measure mode.** The per-client figures come from the viewer alone, as D-CBCY4M2MH23FPM7A states them for one client: join to playable, pump p99, remesh frames, input latency. The server's figures are tick CPU p99, wall p99, `load_overruns`, `missed_ticks`, lateness, steady kbit/s per player and the 20 ms burst peak, generation work p99, CPU per desk edit and network live bytes over the walk.
- **Own load.** They are judged under the scenario's own load, seven light in-process players and one full viewer, and the design says so in the scenario's doc. The single-player server already shares its machine with a client (D-B55FU43Y54ZJ5EEM), so one full client beside it is the real case.
- **Player count.** The decision sizes a server for eight and tests it with two (D-CBCY4M2MH23FPM7A, R1-25). The scenario seats eight, the sized count.
- **Sample counts.** Every percentile figure needs enough samples (R1-11). A tick p99 is read over at least 1,000 ticks a phase (34 s at 30 Hz); a phase shorter than that reports p95 instead.
- **Join to playable is one sample a run** (R2-18): the viewer joins once. It is judged against its budget (5 s, trials.json `join`) and printed in the comparison, but not flagged as a regression, since one sample can't separate a change from noise.

### `frame`: the drawn client

| | |
|---|---|
| World | The standing frame scenario as it is (scripts/frame.sh, frames.sh): one long visit in the windowed client. "Each slice that draws something adds it here at the count play has." |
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
- **Drawing** goes into `frame`'s visit, as frame.sh says.

### The ledger of server tests (R1-13, R2-3)

`server/tests/servers.txt` lists every test that starts a server or a `ScriptedClient`.
- **Compiled in.** support reads it with `include_str!("../servers.txt")`, so the release `world` test binary carries it into the bundle and needs no checkout on the reference machine (scripts/build.sh:146, :269-271; scripts/world.sh:37; D-RU5OXNOXJ2EKDEIZ). Cargo rebuilds the tests when it changes.
- **Keyed by binary and test.** An entry is `<binary>::<test path>`, for example `world::dig::eight_players_building_at_every_tick_hold_the_tick_budget`. The binary is `env!("CARGO_CRATE_NAME")` inside `mod support`, which is the test binary's name; the test path is the thread name libtest gives (under nextest and under `world.sh --test-threads 1` alike). server/tests' 12 files compile into several binaries, so a bare test path could collide.
- **Enforced at the start.** `start_server*` and `ScriptedClient::start*` panic when the key isn't listed: "this test starts a server; extend a `world` phase, or add `<key>` to server/tests/servers.txt with the reason no phase holds it". This catches indirect starts through helpers, which no `rg` would.
- **Grandfathered seed.** Today's tests go under a heading "before 2026-12-10, not judged", one key a line, with no reasons. Writing about 90 reasons in bulk would invent them after the fact and teach readers the column is boilerplate. Only entries below that heading carry a reason, and the unit review judges just those.
- **Ignored tests too.** The `#[ignore]` tests that world.sh and trial.sh run (`players_limit`, `scenario::world`, `eight_players_building_in_view` until it goes) are listed like any other.
- capi's tests start their servers through their own code (capi/tests/c_api.rs). Whether they join the ledger is step 3's call; it says which.

Adding an entry is a line in the merge diff that the reviewer sees, and removing tests shrinks the seed.

## The measured run

- **Command.** `mise run deploy <unit> scenarios`.
  - deploy builds the bundle on the build host (`build.sh linux --bundle`, which builds the release world-test, D-OYBWMZNHOF2TQXQH) and ships it. It builds nothing on the reference machine (D-RU5OXNOXJ2EKDEIZ).
  - The new bundle run `scenarios` (scripts/scenarios.sh) runs, in order and each under its own stamp: `world.sh --ignored --exact scenario::world`, `frame-unsynced.sh` and `ui-screen.sh`.
- **Drawn** (R2-17). With `frame-unsynced` and `ui-screen` in it, `scenarios` is a drawn run, so it is listed in bundle-run.sh's `drawn` list as well as its `measurements` (bundle-run.sh:19-25), and a software-render environment voids all of it. A second run, `scenario-world`, runs only `world` and is undrawn, for a target or a moment without a display.
- **The lock.** `scenarios` is a measurement (`budget_run_measures`).
  - It waits for a quiet machine without the lock, then takes `MORK_DEPLOY_LOCK` exclusively for the whole run.
  - Each script finds itself measured and doesn't wait again, as a trial's rungs don't.
  - A void part makes the run void (exit 3) (D-V5L3RY3OGNJDL3DT).
- **Judging.** `harness scenarios judge <run folder>` reads the `figure` lines and the frame runs' figures (logs.rs already parses those), judges them against trials.json's `budgets`, and writes `report.json` and `report.md`. Over budget fails the run.
- **Recording.** After `harness logs-hold`, `harness scenarios record` adds the report, keyed by the stamp's machine, the code identity (D-RD4M4XKIL3AKTVZI) and the commit, to the results store (owner question 1). A deploy's own folder is overwritten by the next run of the same name (L-F6CYOPBOJF6EGS23), so it can't be the store.
- **Comparing** (R1-11, R2-8). `harness scenarios compare` judges each figure against two references on the same machine and parameters:
  - **the baseline**: the median of the last 5 valid runs (the anchor alone until 5 exist);
  - **the anchor**: a run pinned by the lead or the owner, which moves only by their choice, so creep can't become the new normal.

  A figure is **flagged** when it is worse than either reference by more than a fixed share: 10 % for times, 5 % for bytes and memory. Counts that are 0 when healthy (`load_overruns`, `missed_ticks`) get an absolute allowance instead, 1 over the reference, since 5 % of 0 is 0. Pass 2's median-absolute-deviation term is cut: on 5 runs it is 0 whenever three values are equal, which is the usual case for counts and bucketed percentiles. Join to playable is printed, not flagged (one sample).
- **Confirming before acting.** A flagged figure is a regression only if a second run on the same commit flags it too. The lead runs that rerun before filing or bisecting, so one noisy run costs one run, not a bisect. A breach of budget is confirmed the same way before it fails the record. A figure is filed once, and stays one item while it is flagged against the same anchor.
- **When** (R1-4, R2-7). Not per merge, and not "whenever the lock is free":
  - **Daily.** One run a day on main's head, started by a systemd user timer on the build host (`mork-scenarios.timer`, early morning), so it needs no drive session. It skips the day when no first-parent commit since the last recorded run touches runtime code (core, server, capi, client, content).
  - **On demand.** A unit that claims a performance effect runs it on its own branch before finalize; the lead runs it after a merge it judges risky.
  - **A cap.** At most 4 runs a day on the reference machine, confirming reruns and bisect midpoints included. Past the cap, the work waits for the next day. Each run is a release bundle build on the build host, a quiet-wait of up to an hour, and about 4 minutes or more on the reference machine, which other projects, slice/limits' trials and units' deploys share (D-4DCUEZRCVRYPM5K4, Why). The cadence and the cap are owner question 6.
  - The rate is why: this checkout's main has 179 first-parent commits since 2026-12-09, and review 2 counts 27 merges on 2026-12-10 alone.
- **A regression or breach in a range of several commits** is bisected afterwards, within the cap. Deploy has taken the target's lock since 1d6fee58 (2026-12-09), so every later commit can be bundled and measured (L-FXJDTYU3CTE6LPPL rules out only earlier ones). The lead bundles the range's midpoints and measures them, and the commit found is named.
- **Ownership.** The merged unit is usually closed by the time a run reports. So the lead files one backlog item, marked as performance work, per confirmed regression or breach, naming the commit or the range and the figure. That is where the answer lands, and D-N7G7P7MV55V2NHX2 is amended to say so.
  - A unit that claims a performance effect measures it itself before finalize, with `mise run deploy <unit> scenarios` on its branch, which is how its `perf:` line is evidenced.
  - What is measured and what is not needs no bookkeeping: the results store's last recorded commit against main's head says it (cut from pass 2: the drive log's measured and pending marks).
- **Cost.** The measure spans give 1,000 ticks a phase, so `scenario::world` takes about 4 minutes and the frame runs a few more. That is an estimate, to be measured in step 6 and recorded.

## Growth visibility

- **Per-test times.** nextest writes JUnit (`[profile.default.junit]`). `harness suite-times <junit> [--against <junit>…]` prints:
  - the test count and its change against main;
  - total test-seconds against the median of main's last 5 CI runs, not one run (R1-12). Kept although review 2 offered it as a cut: the crowd and viewer gate needs main's last 5 junit files anyway, so this line costs nothing more, and it is shown, not gated;
  - `world::crowd`'s and `world::viewer`'s phases with their seconds, and each test against its target (the one gate here, R2-2);
  - the 10 slowest tests with their change;
  - the tests added and removed, by name, with times;
  - any test over 5 s, listed by name.
- **Where it shows.** CI's linux job uploads its junit and downloads main's last 5 (`gh run download`, reading CI only), and writes the comparison to the job summary. The lead reads it on the dispatched run before each merge. Nothing is copied into the drive log: the job summary keeps it (R2-19). test.sh prints the same locally.
- **What is a gate and what is shown.**
  - Deterministic gates at every merge: the ledger, and the wall check.
  - Time gates: CI's 105 s hold, kept, and crowd's and viewer's targets.
  - Shown, not gated: test-seconds and the slowest tests, because they are noisy.
- **The rule** (AGENTS.md, a new section "Adding a test"):
  1. Unit tests in the module first.
  2. Behaviour that needs a server is a phase in `support::world`, or in a sibling `world::*` test when its test is at its target; drawing goes in `frame`'s visit.
  3. A new server-starting test goes in the ledger with why no phase holds it.
  4. No assertion on wall time, except a rate ceiling over a whole phase. Performance is a figure.
  5. A unit's performance claim is evidenced by its own `scenarios` run.
- **Review.**
  - The unit review's brief carries `suite-times` and the ledger's diff, and asks whether each new entry's reason holds.
  - A fifth overarching review item reads the CI job summaries of the merges since the last review and the results store's last recorded commit: ledger entries added against phases added, crowd's and viewer's phase times, tests over 5 s, and how far main's head is past the last measured run.

## CI after the change

The linux job stays: check (which now includes the wall check), `mise run test` (MORK_CI=1), pinned assets, the Scenarios step. So does the windows cross-build. What changes:
- **Added:** junit upload, the `suite-times` summary with crowd's and viewer's targets gated, and the ledger enforced by the tests themselves.
- **Kept:** the 105 s hold on the undrawn steps, as the per-merge tripwire (owner question 2). It sits at 77 to 80 of 105 s today. This slice's merges should lower it.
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
- step 6: `scripts/scenarios.sh` and `tools/harness/src/scenarios.rs`.

Title: **The suite asserts only what holds on any host; performance is judged in shared scenarios on the reference machine; a feature extends a scenario before it adds a test**

> ## Context
> The suite did three jobs: the correctness gate, a performance gate through wall-clock bounds, and each unit's proof by a new test. The bounds failed on the shared build host (3 to 7 failures a suite at load 11 to 34) and on CI (the join among seven, three aborts in five runs; a heap total read at a moment), while a pass proved nothing about the reference machine (D-RU5OXNOXJ2EKDEIZ). A test per unit grew test code by 19 k lines in ten days (owner, 2026-12-10).
>
> ## Decision
> - The suite asserts counts read after an event the code emits, outcomes in simulated time, thread CPU against limits no tighter than measured figures allow, and rate ceilings over a whole phase. Other wall readings are hang guards or printed figures.
> - Performance is judged on the reference machine in shared scenarios whose setup the suite's own tests share, recorded with their stamp (D-RD4M4XKIL3AKTVZI) and compared with a rolling baseline and a pinned anchor.
> - A feature extends a shared scenario before it adds a test; a test that starts a server says why no scenario holds it. The shared tests hold a time target, and a phase that would pass it goes into a sibling on the same setup.
>
> ## Why
> A bound that measures the scheduler fails on load the test does not own and teaches reruns (L-2F3F3OPZ7SQ2PKS6). One setup in two modes makes extending the measured path cheaper than writing a test, so the easy thing is the right thing. A rolling baseline with an anchor catches what a budget's headroom and creep both hide.
>
> ## Consequences
> - Budget breaches mostly show after the merge, in a daily run on main, and are owned by a performance backlog item once a rerun confirms them, bisected over the range when it holds several commits.
> - The release limits leave the debug suite.
> - The network runtime's heap totals are figures, not assertions, because no event orders quinn's frees; a free the code orders is asserted on the thread that does it.
> - The trials stay slice/limits' own.
> - How to add a test is AGENTS.md's.

Amends five records (the lead edits these on main, with the decision):
- **D-4DCUEZRCVRYPM5K4.** Its Consequences gain: the suite's growth shows at every merge against main, with the ledger, and the 105 s hold stays as the tripwire (or goes, per owner question 2). Its 120 s on the build host is unchanged.
- **D-CBCY4M2MH23FPM7A.**
  - Decision: "measured … by the standing frame scenario and the bench" becomes "by the standing frame scenario and the world scenario".
  - Consequences: `load_overruns` and `missed_ticks` are `world` figures, not suite assertions, and B-LCRKFUSRH743OFQ5's "the cost" sentence goes.
  - Decision, the allocator sentence (R2-11): "A counting-allocator test holds steady play to no heap growth" becomes "Counting-allocator tests hold the sim and generation threads to no allocation in steady play; the network runtime's live bytes are a `world` figure".
- **D-RST3TMLDWCF77PJZ.**
  - Why: the tests no longer measure the game's timing. Optimising the packages under test keeps the suite fast, and its coarse CPU limits lean on it.
  - Consequences: the release-only bounds are held in the measured `world` scenario, not "the release world run".
- **D-N7G7P7MV55V2NHX2.** A breach or regression found after a unit closed, and confirmed by a rerun, is a performance backlog item the lead files, naming the commit or range. A unit claiming a performance effect evidences it with its own measured run.
- **D-NQZOY45L24TQMRQ7** (R2-11). Its Decision says "The counting-allocator test asserts … no net growth on the network runtime". It becomes: the sim and generation threads are held to no allocation, the seat reuse to none, the fetch stage's free is asserted on the thread that does it, and the network runtime's live bytes are a `world` figure compared run to run, because no event orders quinn's frees (a join's endpoint alone holds a receive buffer of 3,014,656 bytes with GRO, 47,104 without).

It supersedes nothing and touches no cornerstone. It leans on D-276Z5EFVMZJ73CIW (per-build determinism) for the simulated-time proxies, and keeps D-PSG42SGCEEZ762OS's allocation tests. D-PSG42SGCEEZ762OS allows third-party allocation as "a named, measured exception", and a `world` figure is that measurement, so the chain through D-NQZOY45L24TQMRQ7's amendment reads true.

## task/suite-stamp (U-2RO7LTGYAKJ2YYUK)

Kept as it is.
- **It owns** the whole suite's 120 s on the build host, judged by a measured run (the governor, the 7 % share, the wait for quiet, void verdicts). This design changes none of that, and criterion 5's 120 s part defers to it (owner question 5).
- **This slice removes** the tests whose wall bounds fail or void its runs.
- **Its open step stays the owner's:** `drive-calls/deb15-powersave.sh`, then a judged run.
- **The one overlap:** `suite-times` prints beside its verdict in test.sh.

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
- **Dropping CI's 105 s hold.** This leaves nothing per merge on time between rare judged runs (R1-12).

## Risks

- **A proxy is less deterministic than it looks.** This applies to `stalled_walking`, the build accounting's denial set and the input margin. If one flakes, it moves to **M**; it doesn't gain slack.
- **`load_fetched` drifts from the stage.** If a later change puts an `.await` inside the section or frees the scratch elsewhere, the thread test no longer covers the join. The function's doc says it must stay synchronous, and the stage calls it as its only body between reading the frame and returning.
- **CI's runner times are noisy for the crowd and viewer gate.** 1.5 × main's median of 5 leaves room for it; if it flakes, the factor rises, it doesn't become a rerun.
- **`DECLINE_PATIENCE` fires on a starved runner.** It is a constant in core, so it moves to the content if it does.
- **The daily run is skipped** (the lock busy past the quiet-wait, or the cap reached). The next day's run covers the range, and the overarching review sees how far main's head is past the last recorded run.
- **Budgets go unguarded between steps.** `world::crowd` and `world::viewer` carry the release-only asserts until step 6 judges the same budgets, so they hold whenever `world` is deployed, as today (R2-9).

## Open questions for the owner

Recommended option first, each with its reason.

1. **Where the scenario results live.**
   - (a, recommended) A `scenarios/` folder in the dert shelf (LAN Gitea, already pushed and kept in sync). It is private, needs no exception to the push rule, and keeps the machine's name out of the public repo (D-RU5OXNOXJ2EKDEIZ, D-ZPKOLVF6FK4D3ZIK).
   - (b) An orphan `results` branch on origin. It is closer to the code, but shares no history with it, and needs an exception to the both-remotes push rule (R1-23).
2. **CI's 105 s hold.**
   - (a, recommended) Keep it as the per-merge tripwire. With the ledger it is the only thing holding time between the rare judged runs, and it sits at 77 to 80 s, so it hasn't failed green runs since task/ci-margin.
   - (b) Drop it, and rely on the ledger and the summary.
3. **What a regression does.**
   - (a, recommended) A flagged figure is rerun on the same commit; if it holds, the lead files a performance backlog item. Only a confirmed budget breach fails the run. A threshold that fails runs on a shared machine brings the reruns back.
   - (b) A regression fails the run.
4. **The debug thread-CPU limits** (R2-6).
   - (a, recommended) Keep the tick's, generation's and the per-edit share, each at `max(today, 3 × worst)`, per call site; drop the pump's, whose work per call follows scheduling. With today's figures that changes almost nothing:

     | Limit | Today | Worst debug p99 recorded | 3 × worst | Result |
     |---|---|---|---|---|
     | tick busy, thread CPU | 33.3 ms (the tick period, support/mod.rs:1050-1052) | 424 µs | 1.3 ms | 33.3 ms |
     | generation work, thread CPU | 100 ms | 224 µs | 0.67 ms | 100 ms |
     | per-edit share (desk) | 1.39 ms | 0.52 ms | 1.56 ms | 1.56 ms |
     | pump, thread CPU | 16.7 ms | 1,184 µs | 3.6 ms | dropped |

     Worst figures: rg over CI runs 48535547901, 48542600823 and 48545518480 and the baseline suite run on the build host; step 4a adds deb15 under load. Plain 3 × worst would tighten the tick 25-fold and bring back sensitivity to SMT, frequency and steal.
   - (b) Drop them all, so the suite holds no time.
5. **Rewording criterion 5** (the lead edits it on main).
   - (a, recommended) "Implementation reviewed by a fresh reviewer, its Must and Should findings fixed; CI green; three whole-suite runs on the build host under other sessions' load pass with no rerun; the suite's 120 s is judged by task/suite-stamp's measured run." A loaded run is not expected to fit 120 s (D-4DCUEZRCVRYPM5K4), so asking it to contradicts the decision (R1-15).
   - (b) Keep it, and judge a quiet, locked run of this slice's own.

6. **The measured run's cadence** (R2-7). It spends the shared reference machine.
   - (a, recommended) One scheduled run a day on main's head by a timer on the build host, skipped when no runtime commit landed, plus on demand (a unit's performance claim, a risky merge), capped at 4 runs a day with confirming reruns and bisect midpoints counted. Each run is a release bundle build, a quiet-wait of up to an hour and about 4 minutes or more on the reference machine. At 27 merges a day, per merge or "whenever free" would hold it most of the day.
   - (b) Only on demand.
   - (c) More often, with a higher cap.
7. **Rate ceilings as the one wall bound in the suite** (R2-5).
   - (a, recommended) Keep them, judged over a whole phase (bytes over the phase's elapsed time, against the steady or burst rate), and move the 20 ms peaks to `world`. Six rows hold one. Over a phase, a stall's catch-up can't raise the total past the rate times the elapsed time, so load only lowers the figure, and they are the suite's only check that answers go through the pacer. Criterion 2 is reworded (the lead edits it on main): "rg finds no wall-clock assertion left in the suite outside its process guards and its whole-phase rate ceilings".
   - (b) Move them all to `world`, keep criterion 2 as it is, and let the pacer's unit tests hold its arithmetic alone.

## Review 1: where each finding is answered

| Finding | Resolution | Where |
|---|---|---|
| R1-1 Must: `world` too big and contaminated | Split into `world::crowd` (8 at 40 × 24) and `world::viewer` (1 at full view) by default; measure mode takes per-client figures from the viewer; no target until a prototype runs on CI | Shared scenarios, `support::world` |
| R1-2 Must: inputs 30 ticks ahead refused | Stamp at `lead − 1` read from the welcome; a margin, said so | Inventory, world.rs, `a_pushed_back_client_s_inputs_…` |
| R1-3 Must: allocation proxies unbuildable | Pass 2's size-keyed count is replaced in pass 3 (R2-1): the fetch stage's free asserted on its own thread; network byte totals become figures | "How a count stays deterministic"; allocation rows |
| R1-4 Must: per-merge run unworkable | A daily run on main's head and on demand, capped (pass 3, R2-7), runtime commits only; bisect over the range; a perf backlog item owns it; D-N7G7 amended | The measured run, When and Ownership; Draft decision, Amends |
| R1-5 bounds misfiled | Rate ceilings **K** `ceiling` (over a whole phase since pass 3, R2-5); `kbit_over_ticks` dropped; link's rate line removed in pass 3 (R2-14) | "When a rate ceiling stays" |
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
| R2-2 phases unbounded | `phase.<name>.seconds` per phase; crowd and viewer gated at 1.5 × main's median of 5 on CI; the split rule into a sibling `world::*` test with a ledger line | `support::world` rules; Growth visibility |
| R2-3 ledger breaks the bundle; seed busywork | `include_str!`; keys `<CARGO_CRATE_NAME>::<test path>`; seed grandfathered without reasons; ignored tests included | The ledger |
| R2-4 product wall stats leak | `busy_wall`, `lateness`, `uptime`, `.age`, `kbit_per_s` in the check's patterns; every src `*.rs` from its `#[cfg(test)]` line | The rule for wall time |
| R2-5 ceilings at 20 ms; criterion 2 | Ceilings over a whole phase **K**; 20 ms and 500 ms peaks **M** `world`; owner question 7 with criterion 2's rewording | "When a rate ceiling stays"; world.rs rows; question 7 |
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

**Cuts taken** (review 2, Over-engineering): the MAD term; "whenever the lock is free"; the drive log's per-merge growth lines and measured/pending marks; the bulk ledger reasons; the size-keyed counter. **Kept**: test-seconds against main's median of 5, because the crowd and viewer gate needs those 5 junit files anyway and the line is shown, not gated; and, as the review advised, `Wall`, the ledger, the wall check with its allowlist, the crowd/viewer split and `scenarios judge|record` with an anchor.
