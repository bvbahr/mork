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
   - rate ceilings that load can only lower.

   Every other wall read is either a hang guard or a printed figure. Durations that helpers return are a type that can't be compared, so the compiler refuses an assertion on them, and a scoped check refuses raw clock reads (R1-6).
2. **Performance is judged in measured scenarios on the reference machine.** `world` (the server, headless players and one full-view viewer) and `frame` (the drawn client) are run by one command, judged against the budgets, recorded, and compared with a rolling baseline. They run on main's head as the reference machine allows, not per merge. A regression is bisected over the commits in its range and owned by a performance backlog item (R1-4).
3. **The suite shares setup.** `support::world` is the eight-player setup, written once, behind two suite tests (`world::crowd`, `world::viewer`) and the measured scenario. A feature adds a phase or a step, which gives it a check and a figure from the same lines.
4. **Growth is held mechanically.**
   - A ledger lists every test that starts a server or a scripted client, and support's start functions refuse a test missing from it. A new one shows in the merge diff with its reason (R1-13).
   - Each merge also shows the slowest tests and the tests added and removed.
   - CI keeps its 105 s hold as the per-merge tripwire on time (R1-12).

## The rule for wall time in test code

- **`HANG_GUARD`**: 60 s for one wait.
  - fix/step-limit already set `STEP_LIMIT` to that value; step 2 renames it and applies it to the other guards.
  - The panic prints what was waited for, its progress (for example chunks meshed of the total) and how long ago that last changed, so a hang tells apart from slowness (R1-16).
  - nextest's `terminate-after` stays the process guard: 120 s a test, and 300 s for the `world` tests through their own override.
- **`Wall`**, a newtype for every Duration a helper measures (`join`, `enter`, `pump_until`, `stand_until`, `frames_until` and the rest; support/mod.rs:759-843).
  - It has `Display` and `report(name)`. It has no `PartialOrd`, no `Deref` and no `Into<Duration>`.
  - Comparing it fails to compile, so walk.rs:172's `acknowledged < Duration::from_secs(5)` can't be written again (R1-6).
- **`report(name, value, unit)`** prints a `figure <name> <value> <unit>` line and asserts nothing.
- **The check** (scripts/check.sh). `rg` for raw clock reads (`Instant::now`, `.elapsed()`, `SystemTime`, `thread::sleep`, `tokio::time::{sleep,timeout,Instant}`, and in C `now_ms` and `sleep_ms`). It is scoped to:
  - the `tests/` directories, `*/tests.rs` and the C test sources (`client/src/*_test*.c`, `ui_test_main.c`);
  - an explicit list of src files with `#[cfg(test)]` modules, from their `mod tests` line on.

  Each hit must be in support's helpers or on a line marked `// wall: guard`, `pace`, `ceiling` or `synthetic`:

  | Marker | What it marks |
  |---|---|
  | `guard` | a wait limit, or a lower bound on a timer the code owns (a timer never fires early) |
  | `pace` | a sleep that only spaces frames or ticks and decides no outcome |
  | `ceiling` | an upper bound on a rate, where load can only lower the rate (see below) |
  | `synthetic` | an `Instant::now()` used only as the origin of synthetic instants |

  Until steps 4 and 5 remove them, the known outcome-deciding windows are listed in `.config/wall-windows.txt`, which the check accepts. Criterion 2 includes that list being empty (R1-15).

### When a rate ceiling stays in the suite (R1-5)

Some wall bounds can only get safer under load. A rate measured over real elapsed time, on sends that are paced or happen once a tick, falls when the host is slow:
- the pacer doesn't bank idle time (server/src/pacer.rs:147, `a_pacer_that_has_caught_up_does_not_owe_the_quiet_time`);
- a missed tick sends nothing (stats.rs:128).

So the burst, steady, roof and low-rate peaks stay in the suite as **K**, marked `// wall: ceiling`. This keeps the integration check that answers really go through the pacer. Pass 1's `kbit_over_ticks` proxy is dropped: dividing by ticks run would raise the rate on a host that misses ticks, which is a new host dependence.

A **floor** on a rate is the opposite case, because load breaks it. link.rs's floor becomes a per-tick figure: bytes sent per tick run, from the live per-connection counters (`ServerStats.connections`, stats.rs:123; R1-21), held between the same floor and ceiling.

## How a count stays deterministic: wait on an event, not on a window (R1-3)

A count is host-independent only if it is read after an event that the code emits once the counted work is done, on the thread that does it or ordered after it. Two shapes break this while looking like counts:
- **A settle window**: "settled once nothing changed for 100 ms" (allocation.rs `settled`) or "for 40 frames" (the roof's `settled_light`).
- **A read at a moment**: a shared group's live bytes, read as a stage is reached, raced by frees on other threads.

What the counting allocator can and can't give (test-support/src/lib.rs:120-136):
- It keeps per-group totals, and it charges a free to the group of the thread that frees. So a group's byte total moves with whichever thread frees, and when it frees.
- It keeps no per-block record.
- quinn 0.11 frees a connection's state in its endpoint driver after a drain timer (3 × PTO), and mork has no hook at that free. No event mork can emit orders after it.

So the design does three things:
- **Adds a size-keyed count to the allocator.** It counts live allocations of at least a threshold the test sets, process-wide, incremented in `alloc` and decremented in `dealloc` from the `Layout`'s size. It doesn't depend on which thread allocates or frees. A test sets the threshold above every transport buffer and proves it by a control: the same count read after a join that should keep nothing reads 0.
- **Reads it after an event ordered by the protocol.** For the fetch, the client frees the payload and its parse before it sends `Join` (D-VJ4AJBXXRDPTBKNA, the test's own comment). The welcome answers that `Join`, so the client being Connected comes after the free on any host.
- **Stops asserting the network runtime's byte totals at all.** No event orders them, so they become `report` lines and a figure in `world`'s measure mode (network live bytes at the start and end of the walk), where creep shows in the run-to-run comparison.

That is what can't be made host-independent, and where it goes instead.

## Inventory

Fates:
- **P**: a host-independent proxy in the suite (named in the row).
- **M**: a figure in a named measured scenario, judged on the reference machine.
- **R**: removed (with the reason).
- **K**: kept as it is, because it is already host-independent: thread CPU, a count read after an event, or a bound that load can only make safer.
- **G**: a hang guard, at `HANG_GUARD` or already far above normal.

`assert_tick_budget` (support/mod.rs:1089) is split. "Tick split" in the rows means:
- `busy_cpu.count == ticks`: **K**.
- The tick's thread-CPU p99: **K** in debug against a coarse limit set at 3 × the worst debug figure recorded on CI and on deb15 under load (step 4a records them; R1-10). The 8 ms release limit is **M** `world`.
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
| same test (:311), `play_span` (:148-187) | the network floor, the minimum of the group's live bytes sampled through a wall span, must not rise in every span | the network heap doesn't grow in steady play | **R** as an assertion: no event orders quinn's frees. It becomes a `report` line, and **M** `world` (network live bytes over the walk, compared run to run). |
| allocation.rs `a_leave_and_a_join_that_reuse_a_seat_…` (:409, :416) | `pump_for(WARM_UP)`, two 4 s windows, as its warm-up and its "join done" (R1-7) | seat reuse allocates nothing | **P**: wait for the returning client to step (`walk_to`) and for `seats_taken` to equal the players. The zero counts stay **K**. |
| allocation.rs:473-545 `settled`, `SETTLED_FOR` 100 ms inside `SETTLE_WITHIN` 10 s | a group's live bytes count as settled once they hold still for 100 ms | the baseline for heap growth | **R**: its callers move to the size-keyed count, which needs no baseline window |
| allocation.rs:480 `a_join_with_a_fetch_leaves_no_net_heap_on_the_client` | growth of `ClientNetwork` live bytes from a settled baseline to the moment the stage is reached; fetched − largest cached < payload / 4 | the payload and its parse are freed before `Join` is sent | **P**: the size-keyed count of live blocks ≥ payload / 4, read once the client is Connected, the event after `Join`. It is 0 after the fetched join and, as the control, after every cached join. The byte growths become a `report`. This answers the lead's backlog item on CI run 48548226154. |
| allocation.rs `serving_content_…_grows_no_network_heap` | rounds wait for `sessions_ended_lost == ended` (an event), then `settled(Network)` (a window); floors must not grow by a payload a fetch | no payload copy kept per fetch | **P**: the size-keyed count of blocks ≥ payload / 2 after the warm-up rounds and after the counted ones. A kept copy a fetch adds 12. A round still draining holds at most its own 4, so the assertion is that it grows by fewer than one round's fetches. Sim and generation `after == before` stay **K**. |
| allocation.rs `the_clients_pumps_allocate_nothing_…`, `a_session_ended_while_an_answer_waits_…`; interest.rs:179-199; core/tests/actor_table.rs:29, :525; core/src/world/light.rs:963-982; core/src/replica.rs:3030-3061 | a thread's own allocations or live bytes around a synchronous call, or the sim and generation groups' between two events, held to 0 or an exact count | static allocation | **K** |
| allocation.rs:69 `MESHED_WITHIN` 20 s, interest.rs:25 own `STEP_LIMIT` 30 s | waits | that a wait ends | **G** `HANG_GUARD` |
| interest.rs `walk_took` | printed | | `report` |

### server/tests/world.rs

The last column says what happens to each test: **merged** into a `world` test (and deleted), **kept** as its own test, or **measure** (becomes a phase of the measured scenario only). Nothing is deleted that a phase can't hold (R1-9).

| Test | Assertion | What it protects | Fate | Test |
|---|---|---|---|---|
| `clients_agree_on_every_chunk_after_edits_on_a_clean_link`, `…_lossy_link` (`Scenario::finish`, :230) | tick budget; `generation_work.count == jobs`; `work_p99 <= GENERATION_WORK_P99_LIMIT` (thread CPU); `peak_kbit <= BURST` on 20 ms windows; `steady <= STEADY` over 1 s | edits reach every client, and their costs | tick split; count **K**; work p99 **K** debug (coarse limit), release **M** `world` (build); peak and steady **K** `ceiling` | kept |
| `a_client_that_asks_faster_…`, `a_pushed_back_client_is_served_…`, `edited_chunks_are_served_through_fewer_buffers_…`, `a_client_that_leaves_while_pushed_back_frees_its_seat` | counts; waits | pushback | **K**; **G** | kept (capacities differ from `world`'s) |
| `a_pushed_back_client_s_inputs_arrive_in_time_and_its_builds_apply` (:375-415) | `inputs_late == 0` with inputs 4 ticks ahead; `inputs_refused == 0` | inputs don't queue behind chunk answers | **K** with a margin (R1-2): stamp at `lead − 1`, with the lead read from the welcome (`view().input_lead_ticks`, 15 in content/local/server.libsonnet:37, as walk.rs:155 reads it), which is 14 ticks, about 470 ms. Both counts stay 0. This is a margin, not host independence: a loopback delay past 14 ticks is the starvation the test exists to catch. | kept |
| `a_full_outbox_drops_datagrams_…` | waits | digests repair | **G** | kept |
| `leaving_while_answers_wait_for_inbox_buffers_leaks_none` (:474) | a 150 ms sleep so the inbox fills | race setup | **P**: pump until the server's `want_pushbacks` rises, or the counter of answers waiting on inbox buffers if that is the one that moves (step 4c names it) | kept |
| `a_low_stream_rate_holds_…` (:510, :520) | peak ≤ 1.5 × 300 kbit/s on 500 ms wall windows; `elapsed > 2 × WINDOW` | the content's stream rate | peak **K** `ceiling` (R1-5); `elapsed` is a lower bound that load only lengthens, so **K** `guard` | kept |
| `a_client_past_its_limit_is_refused_…` | counts | per-client limit | **K** | kept |
| `an_edit_costs_the_tick_no_more_than_its_share_of_the_budget` (:585, :601) | (busy_cpu delta − idle mean × ticks) / 64 ≤ limit / desk rate; a 2 s sleep for idle ticks | per-edit cost | **K** thread CPU, with the limit re-set from recorded figures (today 1.39 ms against 0.52 measured, about 2.7×; D-RST3TMLDWCF77PJZ, R1-10); the sleep becomes **P**: 60 idle ticks counted; release **M** `world` (desk) | kept |
| `a_tick_full_of_edits_to_fresh_chunks_holds_the_budget` (:635) | tick budget | the desk's cap of 24 (D-6SOY4R5SXJMLFWWL) | tick split; release **M** `world` (desk), where B-5MJ655G37MPYXPNP's figure lives | kept |
| `roof::a_roof_above_…_lights_it_again`, `roof::the_roof_is_known_on_a_lossy_link_by_its_digests` (:690, :804-815) | settled = 40 unchanged frames of 5 ms; `roof_bytes × 8 / took` ≤ burst; steady ≤ 256 over 1 s; tick budget; `column_refetches == 0`, `column_edits_applied == edits_applied` | light under a roof above the followed volume (27 chunks), which is never sent | settle **P**: settled when `column_edits_applied == edits_applied` and the client's applied light version equals the server's; rates **K** `ceiling`; tick split; counts **K** | kept. At 128 m the roof would be inside the view and the property gone (R1-9). |
| `eight_walking_players_hold_the_tick_budget_and_the_steady_rate` (:845-906) | a 10 s wall walk; `mean_walked >= 12 m`; tick budget; steady ≤ 256; `inputs_refused == 0`; `stalled_walking == 0` | walking into ground that wasn't held, at scale | walk span **P**: 300 ticks counted, the same span in simulated time, with walkers starting at a chunk edge. Mean metres over the ticks walked ≥ the test's own ratio, 12 m in 300 ticks, not a speed per input (R1-8). Steady **K** `ceiling`; `inputs_refused` and `stalled_walking` **K** (the sim waits for loads, D-EPAZAW7B2F6GAWUE, so stalls follow ticks; if it flakes it moves to **M**). Tick split. | merged → `world::crowd` (walk) |
| `eight_players_opening_their_view_distances_at_once_keep_the_tick_rate` (:914) | waits; tick budget | eight views opening at once, at 40 × 24 | **G**; tick split | merged → `world::crowd` (open) |
| `a_join_among_seven_idle_players_misses_no_tick` (:961-1012) | `join_and_open` waits (the CI abort); tick budget | a join doesn't stall the others | **G**; tick split. Review 5's rename request is settled: the phase is named for what it holds. | merged → `world::crowd` (join) |
| `eight_players_join_within_the_budget_as_strangers_and_as_known_players` (:1550) | slowest join ≤ `JOIN_LIMIT` 5 s (wall); `sessions_started == 16` | join to playable | join time **M** `world` (the viewer's join, one client, as D-CBCY4M2MH23FPM7A states it); `sessions_started` **K**; waits **G** | merged → `world::crowd` (join) |
| `dig::eight_players_building_at_every_tick_hold_the_tick_budget` (:1720-1768) | 8 s wall; `applied × 4 >= sent × 3`; tick budget; busiest ≤ burst | building at scale | span **P**: 240 ticks; **P** the accounting identity, applied + denied + unstored + stalled == sent, with every denial reason in an allowed set and no count fixed per reason (L-IR7E26O44WORR6HL: Unseen spreads from 31 to 158; R1-8); busiest **K** `ceiling`; tick split | merged → `world::crowd` (build, players gathered first; R1-9) |
| `dig::clients_agree_…_dig_and_build`, `…_on_a_lossy_link` (:1687) | waits; tick budget | edit consistency | **G**; tick split | kept. They fold into `world::crowd` (build) with the link as a parameter only if that phase holds every assertion they hold; step 5 decides and says which. |
| `the_client_view_distance_walked_in_a_straight_line_holds_the_budgets` (:1350-1451) | pump count; pump p99 (thread CPU); `out_of_pages == 0`; tick budget; `peak_kbit` on 20 ms windows; `chunks_wanted <= resident`, `chunks_let_go > 0`; waits; printed filled/near seconds, slowest look, input latency | the client's streaming over a six-chunk walk at the full view distance | counts **K**; pump p99 **R** in debug (a scheduled-late thread pumps more each call, so its CPU follows scheduling; R1-10), release **M** `world` (viewer); peak **K** `ceiling`; tick split; waits **G**; prints `report` → **M** | merged → `world::viewer`, with the same six-chunk `look_from` walk and every assertion (R1-8) |
| `drawn::an_edit_is_drawn_within_a_few_frames_of_its_arrival` (:1290) | `REMESH_FRAMES_LIMIT` 4, release only; `SETTLE_FRAMES` 600 | remesh latency in frames | debug **K** (frame-count guard); the 4 frames **M** `world` (viewer) | merged → `world::viewer` (edit drawn) |
| `players_limit` (ignored, :1031) | prints a verdict | the players trial's rung: N players on one circle, all seeing all | unchanged; slice/limits owns it (R1-17) | kept |
| `players_trial::a_rung_breaks_on_its_budgets_…` | pure | the verdict | **K** | kept |
| `dig::eight_players_building_in_view` (ignored, :1788) | tick; standing ≤ steady; building ≤ burst | building, measured | **M** `world` (build) | measure (deleted once the scenario prints its figures) |
| `mesh_job::bench` (ignored) | prints | mesh cost | a micro-bench, asserts nothing | kept |

### server/tests/scenarios, night.rs, doll.rs, server and core src

| Where | Assertion | What it protects | Fate |
|---|---|---|---|
| link.rs `a_client_joins_hears_the_ticks_and_leaves_cleanly` (:62) | rate within floor..ceiling via `sent_kbit_per_s_since` (wall) | the tick stream's rate | **P**: bytes per tick run, from the live per-connection counters, within the same floor and ceiling |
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
| `join_patience_ms` 5000 | content/local/server.libsonnet:6 | a client starved for 5 s mid-join is let go | **G**, raised to 60 s in the test content (`start_server*` sets it), except in tests of the patience itself |
| `idle_timeout_ms` 10000 | :5 | a starved session times out | **G**, raised to 60 s in the test content, the same way |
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
| **M**, a figure in a measured scenario | 18 | 9 of them only through the tick split |
| **P**, a proxy in the suite | 14 | |
| **K**, kept, already host-independent | 31 | 9 through the tick split; 7 rows hold a rate `ceiling` |
| **G**, a hang guard | 20 | |
| **R**, removed | 5 | the network floor's assertion, `settled`, link's lateness, walk.rs's 5 s, the pump's debug p99 |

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
- **Phases return checks instead of asserting.** Each test asserts once at its end and names every failed check by phase. A phase whose precondition failed is skipped and named. One failure no longer hides the rest; a panic in the code under test still ends the process (D-LBWFFPODJ6TRMWGB).
- **Parameters.** The link conditions and the capacities are parameters of `support::world`, so a lossy or pushed-back variant is the same scenario, not a reason for a new one.
- **Time targets.** None until step 5's prototype runs on CI. The target is then set from that run and recorded in PLAN. Today the tests these two replace take, on CI run 48545518480:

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

**Measure mode.** The per-client figures come from the viewer alone, as D-CBCY4M2MH23FPM7A states them for one client: join to playable, pump p99, remesh frames, input latency. The server's figures are tick CPU p99, wall p99, `load_overruns`, `missed_ticks`, lateness, steady and burst kbit/s per player, generation work p99, CPU per desk edit and network live bytes over the walk.
- **Own load.** They are judged under the scenario's own load, seven light in-process players and one full viewer, and the design says so in the scenario's doc. The single-player server already shares its machine with a client (D-B55FU43Y54ZJ5EEM), so one full client beside it is the real case.
- **Player count.** The decision sizes a server for eight and tests it with two (D-CBCY4M2MH23FPM7A, R1-25). The scenario seats eight, the sized count.
- **Sample counts.** Every percentile figure needs enough samples (R1-11). A tick p99 is read over at least 1,000 ticks a phase (34 s at 30 Hz); a phase shorter than that reports p95 instead.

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
- **A phase.** Behaviour that needs a server and players becomes a phase or a step in `support::world`: a function on its shared state (the server, the players, the counters before and after) that returns its checks and figures. It runs in `world::crowd` or `world::viewer` and in `scenario::world`, so the check and the measurement are the same lines. That is less code than a new test: no setup, no waits, no ledger entry.
- **A figure** is `report("phase.kpi", value, unit)`. A budget for it is one entry in trials.json's `budgets` with the deciding record as its `ref`, agreed with slice/limits while that slice is open. A figure with no budget is recorded and compared, not judged.
- **Drawing** goes into `frame`'s visit, as frame.sh says.

### The ledger of server tests (R1-13)

`server/tests/servers.txt` lists every test that starts a server or a `ScriptedClient`, by its full name, each with a one-line reason why no phase could hold it, for example "capacities: one seat and one answer buffer".
- `start_server*` and `ScriptedClient::start*` in support read the test's name from its thread (libtest names it) and panic if the name isn't in the ledger: "this test starts a server; extend a `world` phase, or add it to server/tests/servers.txt with the reason no phase holds it".
- capi's tests start their servers through their own code (capi/tests/c_api.rs). Whether they join the ledger is step 3's call; it says which.
- This catches indirect starts through helpers, which no `rg` would.
- Adding an entry is a line in the merge diff that the reviewer sees, and removing tests shrinks it.

The ledger starts with today's tests: server/tests has 97 test functions, and most of them start a server.

## The measured run

- **Command.** `mise run deploy <unit> scenarios`.
  - deploy builds the bundle on the build host (`build.sh linux --bundle`, which builds the release world-test, D-OYBWMZNHOF2TQXQH) and ships it. It builds nothing on the reference machine (D-RU5OXNOXJ2EKDEIZ).
  - The new bundle run `scenarios` (scripts/scenarios.sh) runs, in order and each under its own stamp: `world.sh --ignored --exact scenario::world`, `frame-unsynced.sh` and `ui-screen.sh`.
- **The lock.** `scenarios` is a measurement (`budget_run_measures`).
  - It waits for a quiet machine without the lock, then takes `MORK_DEPLOY_LOCK` exclusively for the whole run.
  - Each script finds itself measured and doesn't wait again, as a trial's rungs don't.
  - A void part makes the run void (exit 3) (D-V5L3RY3OGNJDL3DT).
- **Judging.** `harness scenarios judge <run folder>` reads the `figure` lines and the frame runs' figures (logs.rs already parses those), judges them against trials.json's `budgets`, and writes `report.json` and `report.md`. Over budget fails the run.
- **Recording.** After `harness logs-hold`, `harness scenarios record` adds the report, keyed by the stamp's machine, the code identity (D-RD4M4XKIL3AKTVZI) and the commit, to the results store (owner question 1). A deploy's own folder is overwritten by the next run of the same name (L-F6CYOPBOJF6EGS23), so it can't be the store.
- **Comparing** (R1-11). `harness scenarios compare` judges each figure against two references on the same machine and parameters:
  - **the baseline**: the median of the last 5 valid runs;
  - **the anchor**: a run pinned by the lead or the owner, which moves only by their choice, so creep can't become the new normal.

  A figure is **regressed** when it is worse than either reference by more than the larger of a fixed share (10 % for times, 5 % for bytes, memory and counts) and 3 × its median absolute deviation over those 5 runs. Otherwise it is **steady** or **improved**. A breach of budget fails the run; a regression is flagged (owner question 3).
- **When** (R1-4). On main's head, coalesced. The lead starts `scenarios` whenever:
  - the reference machine's lock is free;
  - and at least one first-parent commit since the last recorded run touches runtime code (core, server, capi, client, content). Records, docs, scripts and tests alone don't count.

  At least one run a night covers whatever the day left. The rate is high: this checkout's main has 179 first-parent commits since 2026-12-09, and the reviewer counts 27 merges on 2026-12-10 alone. So per merge is out: it would hold the shared reference machine most of the day behind waits of up to an hour.
- **A regression or breach in a range of several commits** is bisected afterwards. Deploy has taken the target's lock since 1d6fee58 (2026-12-09), so every later commit can be bundled and measured (L-FXJDTYU3CTE6LPPL rules out only earlier ones). The lead bundles the range's midpoints and measures them, and the commit found is named.
- **Ownership.** The merged unit is usually closed by the time a run reports. So the lead files one backlog item, marked as performance work, per regression or breach, naming the commit or the range and the figure. That is where the answer lands, and D-N7G7P7MV55V2NHX2 is amended to say so.
  - A unit that claims a performance effect still measures it itself before finalize, with `mise run deploy <unit> scenarios` on its branch, which is how its `perf:` line is evidenced.
  - The drive log marks a merge's range "measured" or "pending", and the overarching review counts pending ranges.
- **Cost.** The measure spans give 1,000 ticks a phase, so `scenario::world` takes about 4 minutes and the frame runs a few more. That is an estimate, to be measured in step 6 and recorded.

## Growth visibility

- **Per-test times.** nextest writes JUnit (`[profile.default.junit]`). `harness suite-times <junit> [--against <junit>…]` prints:
  - the test count and its change against main;
  - total test-seconds against the median of main's last 5 CI runs, not one run (R1-12);
  - the 10 slowest tests with their change;
  - the tests added and removed, by name, with times;
  - any test over 5 s, listed by name.
- **Where it shows.** CI's linux job uploads its junit and downloads main's last 5 (`gh run download`, reading CI only), and writes the comparison to the job summary. The lead reads it on the dispatched run before each merge and copies its first lines into the drive log. test.sh prints the same locally.
- **What is a gate and what is shown.**
  - Deterministic gates at every merge: the ledger, and the wall check.
  - The time tripwire: CI's 105 s hold, kept.
  - Shown, not gated: test-seconds and the slowest tests, because they are noisy.
- **The rule** (AGENTS.md, a new section "Adding a test"):
  1. Unit tests in the module first.
  2. Behaviour that needs a server is a phase in `support::world`; drawing goes in `frame`'s visit.
  3. A new server-starting test goes in the ledger with why no phase holds it.
  4. No assertion on wall time. Performance is a figure.
  5. A unit's performance claim is evidenced by its own `scenarios` run.
- **Review.**
  - The unit review's brief carries `suite-times` and the ledger's diff, and asks whether each new entry's reason holds.
  - A fifth overarching review item reads the drive log's growth lines and pending measured ranges since the last review: ledger entries added against phases added, the test-seconds trend, and tests over 5 s.

## CI after the change

The linux job stays: check (which now includes the wall check), `mise run test` (MORK_CI=1), pinned assets, the Scenarios step. So does the windows cross-build. What changes:
- **Added:** junit upload, the `suite-times` summary, and the ledger enforced by the tests themselves.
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
  - server/tests/support/mod.rs#HANG_GUARD
  - server/tests/support/mod.rs#Wall
  - server/tests/support/world.rs
  - server/tests/servers.txt
  - scripts/check.sh
  - scripts/scenarios.sh
  - tools/harness/src/scenarios.rs
  - tools/harness/trials.json
  - .config/nextest.toml
  - .github/workflows/ci.yml
  - AGENTS.md
```

Title: **The suite asserts only what holds on any host; performance is judged in shared scenarios on the reference machine; a feature extends a scenario before it adds a test**

> ## Context
> The suite did three jobs: the correctness gate, a performance gate through wall-clock bounds, and each unit's proof by a new test. The bounds failed on the shared build host (3 to 7 failures a suite at load 11 to 34) and on CI (the join among seven, three aborts in five runs; a heap total read at a moment), while a pass proved nothing about the reference machine (D-RU5OXNOXJ2EKDEIZ). A test per unit grew test code by 19 k lines in ten days (owner, 2026-12-10).
>
> ## Decision
> - The suite asserts counts read after an event the code emits, outcomes in simulated time, thread CPU against coarse limits set from measured figures, and rate ceilings load can only lower. Other wall readings are hang guards or printed figures.
> - Performance is judged on the reference machine in shared scenarios whose setup the suite's own tests share, recorded with their stamp (D-RD4M4XKIL3AKTVZI) and compared with a rolling baseline and a pinned anchor.
> - A feature extends a shared scenario before it adds a test; a test that starts a server says why no scenario holds it.
>
> ## Why
> A bound that measures the scheduler fails on load the test does not own and teaches reruns (L-2F3F3OPZ7SQ2PKS6). One setup in two modes makes extending the measured path cheaper than writing a test, so the easy thing is the right thing. A rolling baseline with an anchor catches what a budget's headroom and creep both hide.
>
> ## Consequences
> - Budget breaches mostly show after the merge, in a coalesced run on main, and are owned by a performance backlog item, bisected over the range when it holds several commits.
> - The release limits leave the debug suite.
> - The network runtime's heap totals are figures, not assertions, because no event orders quinn's frees.
> - The trials stay slice/limits' own.
> - How to add a test is AGENTS.md's.

Amends (the lead edits these on main, with the decision):
- **D-4DCUEZRCVRYPM5K4.** Its Consequences gain: the suite's growth shows at every merge against main, with the ledger, and the 105 s hold stays as the tripwire (or goes, per owner question 2). Its 120 s on the build host is unchanged.
- **D-CBCY4M2MH23FPM7A.**
  - Decision: "measured … by the standing frame scenario and the bench" becomes "by the standing frame scenario and the world scenario".
  - Consequences: `load_overruns` and `missed_ticks` are `world` figures, not suite assertions, and B-LCRKFUSRH743OFQ5's "the cost" sentence goes.
- **D-RST3TMLDWCF77PJZ.**
  - Why: the tests no longer measure the game's timing. Optimising the packages under test keeps the suite fast, and its coarse CPU limits lean on it.
  - Consequences: the release-only bounds are held in the measured `world` scenario, not "the release world run".
- **D-N7G7P7MV55V2NHX2.** A breach or regression found after a unit closed is a performance backlog item the lead files, naming the commit or range. A unit claiming a performance effect evidences it with its own measured run.

It supersedes nothing and touches no cornerstone. It leans on D-276Z5EFVMZJ73CIW (per-build determinism) for the simulated-time proxies, and keeps D-PSG42SGCEEZ762OS's allocation tests.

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
- **The size-keyed threshold sits below a transport buffer.** The control (a join that keeps nothing reads 0) fails first, naming the threshold.
- **`DECLINE_PATIENCE` fires on a starved runner.** It is a constant in core, so it moves to the content if it does.
- **The coalesced run is skipped when the lock is busy.** The nightly floor and the overarching review's count of pending ranges catch that.
- **Budgets go unguarded between steps.** The release limits stay asserted in the release `world.sh` until step 6's measured run judges them (PLAN).

## Open questions for the owner

Recommended option first, each with its reason.

1. **Where the scenario results live.**
   - (a, recommended) A `scenarios/` folder in the dert shelf (LAN Gitea, already pushed and kept in sync). It is private, needs no exception to the push rule, and keeps the machine's name out of the public repo (D-RU5OXNOXJ2EKDEIZ, D-ZPKOLVF6FK4D3ZIK).
   - (b) An orphan `results` branch on origin. It is closer to the code, but shares no history with it, and needs an exception to the both-remotes push rule (R1-23).
2. **CI's 105 s hold.**
   - (a, recommended) Keep it as the per-merge tripwire. With the ledger it is the only thing holding time between the rare judged runs, and it sits at 77 to 80 s, so it hasn't failed green runs since task/ci-margin.
   - (b) Drop it, and rely on the ledger and the summary.
3. **What a regression does.**
   - (a, recommended) It is flagged, and the lead files a performance backlog item. Only a budget breach fails the run. A threshold on a noisy machine that fails runs brings the reruns back.
   - (b) A regression fails the run.
4. **The debug thread-CPU limits.**
   - (a, recommended) Keep the tick's and generation's, each re-set to 3 × the worst debug figure recorded on CI and on deb15 under load (step 4a records them), and drop the pump's. The pump's work per call follows scheduling.
   - (b) Drop them all, so the suite holds no time.
5. **Rewording criterion 5** (the lead edits it on main).
   - (a, recommended) "Implementation reviewed by a fresh reviewer, its Must and Should findings fixed; CI green; three whole-suite runs on the build host under other sessions' load pass with no rerun; the suite's 120 s is judged by task/suite-stamp's measured run." A loaded run is not expected to fit 120 s (D-4DCUEZRCVRYPM5K4), so asking it to contradicts the decision (R1-15).
   - (b) Keep it, and judge a quiet, locked run of this slice's own.

## Review 1: where each finding is answered

| Finding | Resolution | Where |
|---|---|---|
| R1-1 Must: `world` too big and contaminated | Split into `world::crowd` (8 at 40 × 24) and `world::viewer` (1 at full view) by default; measure mode takes per-client figures from the viewer; no target until a prototype runs on CI | Shared scenarios, `support::world` |
| R1-2 Must: inputs 30 ticks ahead refused | Stamp at `lead − 1` read from the welcome; a margin, said so | Inventory, world.rs, `a_pushed_back_client_s_inputs_…` |
| R1-3 Must: allocation proxies unbuildable | A size-keyed, thread-independent count added to the allocator; read after Connected (ordered after the free by the protocol); network byte totals become figures, said plainly | "How a count stays deterministic"; allocation rows |
| R1-4 Must: per-merge run unworkable | Coalesced on main's head when free, runtime commits only, nightly floor; bisect over the range; a perf backlog item owns it; D-N7G7 amended | The measured run, When and Ownership; Draft decision, Amends |
| R1-5 bounds misfiled | Rate ceilings **K** `ceiling`; `kbit_over_ticks` dropped; link's floor per tick run | "When a rate ceiling stays" |
| R1-6 leaky check | `Wall` newtype; scoped `rg`; tokio and C patterns; `synthetic` marker | The rule for wall time |
| R1-7 missing rows | STOP_WAIT_MS, prune-builds-test, leave-and-join, product timers, residency.rs:472, link `ended.age` | Inventory (rows and the product timers table) |
| R1-8 lost coverage | Walk 300 ticks from chunk edges, ratio kept; build accounting with an allowed set; the viewer keeps the six-chunk walk and all assertions | world.rs rows; `world::viewer` |
| R1-9 phases don't compose | Roof kept (at 128 m its property is gone); gather before build; link and capacities parameters; a merged/kept column; phases return checks | world.rs table; `support::world` rules |
| R1-10 CPU limits unmeasured | Limits re-set at 3 × the recorded worst; the pump's debug limit dropped | Tick split; owner question 4 |
| R1-11 creep and noise | Median of 5 plus a pinned anchor; max(share, 3 × MAD); 1,000 samples for p99, else p95 | The measured run, Comparing; Measure mode |
| R1-12 no per-merge time gate | 105 s kept as the tripwire; test-seconds against main's median of 5 | Growth visibility; CI; owner question 2 |
| R1-13 no mechanical check of the add-a-test rule | The ledger, enforced by support's start functions at run time | The ledger of server tests |
| R1-14 decision form and amendments | `read_if` and refs added; "how" moved out; D-RST3, D-N7G7 and D-CBCY's Decision amended; D-4DCU conditional | Draft decision |
| R1-15 plan order, size, criterion 5, limits | The check's temporary allowlist; the proxies split in three (step 4a to 4c); the rule, ledger and summary right after step 2; criterion 5 reworded as a question; limits untouched | PLAN; owner question 5; slice/limits |
| R1-16 hang guard | Progress in the panic; a `world` override at 300 s; priority revisited | The rule for wall time; CI |
| R1-17 players trial | Kept as is | Inventory; slice/limits |
| R1-18 frame's two modes and drawn accretion | Said plainly; the drawn evidence inventoried; folding filed as backlog | `frame`; Inventory, Elsewhere; Harvest |
| R1-19 to R1-25 Nits | 105 versus 120 corrected; the merge arithmetic listed; live per-connection counters; synthetic `std` instants; dert shelf recommended, and the orphan branch's push-rule exception named; the terrain counter named as new; "sized for 8, tested with 2" quoted | Problem; `support::world`; the rate section; Inventory; owner question 1; terrain row; Measure mode |
