# Design

## Problem

Today the suite does three jobs at once:
- It is the correctness gate.
- It is a performance gate, through wall-clock bounds in its server tests.
- It is where every unit proves itself, by adding a test.

Each job distorts the other two, and the evidence shows it.

**Wall-clock bounds fail on loaded hosts and pass without proving anything.**
- deb15 runs at load 11 to 34. There, the tick-budget and view-opening assertions fail 3 to 7 times a suite and pass alone (STATE Notes).
- On CI, `a_join_among_seven_idle_players_misses_no_tick` aborted twice in three runs. One example is run 48538913471: SIGABRT at 25.65 s with "the view distance did not open" at server/tests/world.rs:968.
- That message is `STEP_LIMIT` (server/tests/support/mod.rs:55, 20 s). The test takes 10.7 to 11.3 s on CI (runs 48542600823 and 48535547901) and 21.9 s on deb15 at load about 2 (this design's suite run). So the "guard" sits at about twice the normal time and acts as a wall bound.
- A pass on either host says nothing about the reference machine. Only release figures measured there count (D-CBCY4M2MH23FPM7A, D-RU5OXNOXJ2EKDEIZ).

**The suite grows by accretion.**
- Since 2026-12-01, test code grew by 19,203 lines and lost 4,777. That is `git log --numstat` over server/tests, core/tests, capi/tests, tools/*/tests, the client's test sources and scripts/*test*.
- server/tests/world.rs has 72 functions in 1,976 lines, with 68 lines that read `Instant`, `elapsed()` or `STEP_LIMIT`.
- Its 25 suite tests take 138.9 of the suite's 267.1 test-seconds (52 %). One more test, `players_limit`, is ignored.
- Five eight-player tests each start their own server and eight clients to hold the same budgets under different motions:
  - `eight_walking_players_hold_the_tick_budget_and_the_steady_rate`
  - `eight_players_opening_their_view_distances_at_once_keep_the_tick_rate`
  - `a_join_among_seven_idle_players_misses_no_tick`
  - `eight_players_join_within_the_budget_as_strangers_and_as_known_players`
  - `dig::eight_players_building_at_every_tick_hold_the_tick_budget`

  A sixth, `dig::eight_players_building_in_view`, is an ignored measurement with the same setup.

**The suite sits at its budget.**
- CI's whole suite reads 119 to 122 s of its 120 s (runs 48545518480, 48542600823 and 48535547901).
- The tail of the Rust step is the slowest world test. This design's run on deb15 shows it:
  - `rust tests` step: 38 s;
  - slowest test: `a_join_among_seven_idle_players_misses_no_tick`, 21.9 s;
  - next: `the_client_view_distance_walked_in_a_straight_line_holds_the_budgets`, 18.6 s.

The owner's concern (chat, 2026-12-10) is that a rule alone won't hold: adding a test per feature is the easy thing, so the suite grows without anything integrating. The design has to make extending a shared scenario cheaper than writing a new test.

## Approach

Four changes, each one the condition for the next:

1. **The suite asserts only host-independent things.** That means counts, outcomes in simulated time (server ticks, frames counted, bytes per tick) and thread CPU time held to a coarse limit. Every wall read left in test code is one of two things:
   - a hang guard far above normal;
   - a figure that is printed and never asserted.

   A check enforces this, so the rule needs no one to remember it.
2. **Performance is judged in two canonical scenarios on the reference machine:** `world` (server plus headless clients) and `frame` (the drawn client). Each is written once and runs in two modes:
   - *check*: short spans counted in ticks and frames, debug build, in the suite, asserting counts;
   - *measure*: long spans, release build, on the reference machine under its lock, printing figures that the harness judges against the budgets.

   A feature extends a scenario by adding a phase. That gives it a correctness check and a measurement from the same lines, so extending is less code than a new test and is the only way to get measured.
3. **One measured run:** `mise run deploy <unit> scenarios`. It runs both scenarios on the reference machine, judges them against one budgets file, and records the result with its stamp. It then compares the result with the previous valid run on that machine and names any regression. The lead runs it after every merge to main.
4. **Growth shows at every merge.** Each CI run's job summary lists:
   - the slowest tests;
   - the tests added and removed;
   - the change in test-seconds against main's last run.

   AGENTS.md states the rule for adding a test, and the overarching review checks the merges against it.

### The rule for wall time in test code

A test may read the wall clock only through two helpers in `server/tests/support` (and their twins in core, capi and tools):
- `HANG_GUARD`: 60 s for one wait. That is about three times the slowest whole test seen (21.9 s), and it panics naming what it waited for. nextest's `terminate-after` (12 × 10 s, `.config/nextest.toml`) stays as the process guard.
- `report`: prints a figure on a `figure <name> <value> <unit>` line and asserts nothing.

A check in `mise run check` (scripts/check.sh) runs `rg` over test code for `Instant::now`, `.elapsed()`, `SystemTime` and `thread::sleep`. Each hit must be in one of those helpers, or on a line marked `// wall: <guard|pace|report>`:
- `pace` marks a sleep that only spaces frames or ticks and decides no outcome, such as `frames_until`'s 5 ms frames.
- A wall-clock lower bound on a timer the code owns counts as `guard`, since a timer never fires early (cache.rs:406).

An assertion on a wall reading fails the check. This is criterion 2's "rg finds none outside process guards", made mechanical.

### How a count stays deterministic: wait on an event, not on a window

A count is host-independent only if it is read at a point the code under test defines. Two shapes in the suite break this while looking like counts:

- **A settle window.** "Settled once nothing changed for 100 ms" (allocation.rs `settled`) or "for 40 frames" (the roof's `settled_light`) depends on how fast the other threads ran in that window. On a loaded host, work still in flight looks settled.
- **A read at a moment.** A shared group's live bytes read the instant a stage is reached are raced by frees on another thread (allocation.rs `a_join_with_a_fetch_leaves_no_net_heap_on_the_client`, which failed so on CI run 48548226154).

The rule: a test reads a count after an **event**, and the code under test emits that event after the work the count depends on. The event is a counter the test waits on through `wait_for` or `pump_until`, both under `HANG_GUARD`, for example:
- `residency_settled`;
- `column_edits_applied == edits_applied`;
- a connection's state freed (`connections_dropped`, new);
- a stage's scratch released (new).

When no event orders a cross-thread free, the assertion counts what the property is about, such as a live block of the payload's size, rather than a total that other threads move. The wall check above refuses the windows, because each is a `sleep` deciding an outcome. A new event counter is a few lines in the code's stats, and the cost is worth paying because it also documents the ordering the test relies on.

## Inventory

Fates:
- **P**: a host-independent proxy in the suite (the proxy is named).
- **M**: a figure in a named shared scenario, judged on the reference machine.
- **R**: removed (the reason is given).
- **K**: kept as it is, because it is already host-independent (thread CPU, a count, or a bound that load can only make safer).
- **G**: a hang guard, rewritten as `HANG_GUARD` or left as it is when it is already far above normal.

`assert_tick_budget` (support/mod.rs:1089) is split, and its four parts recur in the rows below:
- `busy_cpu.count == ticks`: **K**.
- The tick's thread-CPU p99 against `tick_p99_limit`: **K** in debug, against the tick period (33 ms), as a coarse check. The 8 ms release limit is **M** `world`.
- `load_overruns == 0` and `missed_ticks == 0`: **M** `world`. They are wall bounds by nature (D-CBCY4M2MH23FPM7A, Consequences).

Below, "tick split" means exactly this.

### server/tests/support/mod.rs, allocation.rs, interest.rs

| Where | Assertion | What it protects | Fate |
|---|---|---|---|
| support:55 `STEP_LIMIT` 20 s, used by `pump_to`, `pump_doing` (`pump_until`, `stand_until`) and `wait_for` | panics after 20 s | that a wait ends | **G**: `HANG_GUARD` 60 s. At 20 s it fired at about 2× normal (CI run 48538913471). |
| support `ScriptedClient::join` and `enter` | return wall Durations | join time | **M** `world` (join phase) |
| support `take_input_latency`, `applied_after` | wall latency of inputs | input responsiveness | **M** `world`; printed only today |
| support `tick_p99_limit`, `assert_tick_budget` | see the split above | the tick budget | tick split |
| allocation.rs:42 `WARM_UP` 4 s, :53 `SPAN` 1 s × 3, `pump_for` | allocation counts over wall spans | no allocation in steady ticks (D-PSG42SGCEEZ762OS) | **P**: spans counted in server ticks (120 to warm up, 3 × 30 to count). The assertion, zero allocations, is already a count. This also cuts `steady_ticks_allocate_nothing…` (10.8 s on CI and on deb15). |
| allocation.rs:69 `MESHED_WITHIN` 20 s, `settled` `SETTLE_WITHIN` 10 s | wait limits | that a wait ends | **G** `HANG_GUARD` |
| allocation.rs:473 to :545 `settled`, `SETTLED_FOR` 100 ms inside `SETTLE_WITHIN` 10 s | a group's live bytes count as settled once they hold still for 100 ms of wall | the baseline a heap growth is measured from | **P**: settled on an event, not a window. The connection-state drops the test waits out are counted: a `connections_dropped` counter in the network runtime, server and client, bumped when a connection's state is freed. The test waits until it equals the connections opened, then reads once. |
| allocation.rs:480 `a_join_with_a_fetch_leaves_no_net_heap_on_the_client` | `fetched - largest cached < payload / 4`, where each growth is `group_live_bytes(ClientNetwork)` read the moment the content stage is reached, minus the `settled` baseline | the fetch's payload and its parse are freed before `Join` is sent (D-VJ4AJBXXRDPTBKNA) | **P**, two changes. (1) Read on an event that orders after the free: the client bumps a counter once the stage's scratch is released, and the test waits for it rather than for the stage alone. (2) Assert on what the property is about: the count of live blocks in the group at least a quarter payload in size is 0 at that event. Transport buffers rising and falling on another thread no longer move the assertion. Its byte growths become a `report`. Main's CI run 48548226154 at db722032 failed it once: fetched +3,060,066 bytes against cached [-71, 1561, 1539, 1511, 25], and the same code passed an hour before. The lead's backlog item on that failure is answered by this row. |
| allocation.rs `serving_content_allocates_nothing_…_grows_no_network_heap` | rounds wait for `sessions_ended_lost == ended` (an event), then `settled(Network)` (a window); the settled floors must not grow by a payload a fetch | no payload copy kept per fetch | Sim and generation allocations `after == before` **K** (owned threads, bracketed by events). The floors **P**: read after the server's `connections_dropped` reaches the round's count, as above. |
| allocation.rs `steady_ticks_…_grow_no_network_heap` (`play_span` :148 to :187) | the network floor is the minimum of `group_live_bytes(Network)` sampled while `pump_for` runs a wall span; it must not rise in every one of the spans | the network runtime's heap doesn't grow in steady play | **P**: spans counted in ticks, with the floor sampled once per tick each client receives. Sim and generation `(0, 0)` **K**. |
| allocation.rs `the_clients_pumps_allocate_nothing_…`, `a_leave_and_a_join_that_reuse_a_seat_…`, `a_session_ended_while_an_answer_waits_…`; interest.rs:179 to :199; core/tests/actor_table.rs:29, :525; core/src/world/light.rs:963 to :982; core/src/replica.rs:3030 to :3061 | allocations or live bytes of the calling thread, or of the sim and generation groups, before and after, held to 0 (or an exact count) | static allocation (D-PSG42SGCEEZ762OS) | **K**: a thread's own counts around a synchronous call, or an owned group's counts bracketed by events (`wait_for` on a stats counter), come out the same on any host. Their `MESHED_WITHIN` waits are **G**. |
| interest.rs:25 own `STEP_LIMIT` 30 s; `walk_took` | guard; printed | that a wait ends | **G** `HANG_GUARD`; `report` |

### server/tests/world.rs

| Test | Assertion | What it protects | Fate |
|---|---|---|---|
| `clients_agree_on_every_chunk_after_edits_on_a_clean_link`, `…_on_a_lossy_link` (`Scenario::finish`, :230) | tick budget | tick | tick split |
| same | `generation_work.count == jobs` | every job measured | **K** |
| same | `work_p99 <= GENERATION_WORK_P99_LIMIT` (thread CPU; 100 ms debug, 8 ms release) | generation cost | **K** in debug; release **M** `world` (edits phase) |
| same | `peak_kbit <= BURST_KBIT_LIMIT`, on 20 ms wall windows (`settle`, :118) | streaming burst | **M** `world`. In the suite, **P**: the pacer's own tests on tokio's clock (server/src/pacer.rs, `answers_are_spaced_by_their_time_on_the_wire`, `a_pacer_that_has_caught_up_does_not_owe_the_quiet_time`) |
| same | `steady <= STEADY_KBIT_LIMIT` over 1 s of wall (`steady_kbit`, :168) | steady rate | **P**: bytes sent per player over 30 counted ticks × tick rate (a new `kbit_over_ticks(before, after)` in support, from `sent_bytes` and `ticks`, server/src/stats.rs:31,42). Also **M** `world`. |
| `a_client_that_asks_faster_…`, `a_pushed_back_client_is_served_…`, `edited_chunks_are_served_through_fewer_buffers_…`, `a_client_that_leaves_while_pushed_back_frees_its_seat` | counts; `STEP_LIMIT` waits | pushback | **K** counts; **G** waits |
| `a_pushed_back_client_s_inputs_arrive_in_time_and_its_builds_apply` (:415) | `inputs_late == 0` with inputs 4 ticks ahead; `inputs_refused == 0` | inputs don't queue behind chunk answers | **P**: inputs sent 30 ticks ahead, so only the starvation this test is about, many ticks behind answers, makes one late; `inputs_refused` **K**. The 4-tick lead's lateness is **M** `world` (late inputs figure). |
| `a_full_outbox_drops_datagrams_…` | waits only | digests repair | **G** |
| `leaving_while_answers_wait_for_inbox_buffers_leaks_none` (:474) | 150 ms sleep so the inbox fills | race setup | **P**: pump until the server's `want_pushbacks` rises, or the client's inbox-full counter if that is the one that moves (named in step 3), rather than a sleep |
| `a_low_stream_rate_holds_for_a_client_that_asks_for_everything_at_once` (:510, :520) | peak ≤ 1.5 × 300 kbit/s on 500 ms wall windows; `elapsed > 2 × WINDOW` | the content's stream rate | **P**: bytes over counted ticks ≤ the rate × 1.5, and every want served (count). The window peak is held by the pacer tests above. The `elapsed` lower bound is **R**, since it only made sure the windows existed. |
| `a_client_past_its_limit_is_refused_…` | counts | per-client limit | **K** |
| `an_edit_costs_the_tick_no_more_than_its_share_of_the_budget` (:585, :601) | (busy_cpu delta − idle mean × ticks) / 64 ≤ limit / desk rate; 2 s sleep for the idle ticks | per-edit cost | **K** (thread CPU; debug limit). The sleep becomes **P**: wait for 60 idle ticks counted. The release cost a desk edit is **M** `world` (desk phase). |
| `a_tick_full_of_edits_to_fresh_chunks_holds_the_budget` (:635) | tick budget | the desk's cap of 24 (D-6SOY4R5SXJMLFWWL) | tick split. The 8 ms is **M** `world` (desk phase), where B-5MJ655G37MPYXPNP's figure lives. |
| `roof::a_roof_above_…_lights_it_again`, `roof::the_roof_is_known_on_a_lossy_link_by_its_digests` (:690 `settled_light`, :804, :805, :815) | settled = 40 unchanged frames of 5 ms; `roof_bytes × 8 / took` ≤ burst; steady ≤ 256 over 1 s wall; tick budget | light under a roof; its stream | settle **P** (settled when `column_edits_applied == edits_applied` and the client's applied light version equals the server's); burst **M** `world` (roof phase); steady **P** `kbit_over_ticks`; tick split. `column_refetches == 0` and `column_edits_applied == edits_applied` stay **K**. |
| `eight_walking_players_hold_the_tick_budget_and_the_steady_rate` (:845 to :906) | 10 s wall walk; `mean_walked >= 12 m`; tick budget; steady ≤ 256; `inputs_refused == 0`; `stalled_walking == 0` | walking at scale | Merged into `world`'s walk phase. Check: 60 ticks of walking; **P** metres per applied walking input ≥ 90 % of walk speed (from the sim's positions, not the wall); steady **P**; `inputs_refused` and `stalled_walking` **K* ** (\* the sim waits for loads, D-EPAZAW7B2F6GAWUE, so stalls follow ticks. If it ever flakes, it moves to **M**). Measure: the 10 s walk, tick, steady **M**. |
| `eight_players_opening_their_view_distances_at_once_keep_the_tick_rate` (:914) | `open_together` `STEP_LIMIT`; tick budget | many views opening at once | Merged into `world`'s open phase: **G** wait; tick split |
| `a_join_among_seven_idle_players_misses_no_tick` (:961, :968, :1012) | `join_and_open` `STEP_LIMIT` (the CI abort); tick budget | a join doesn't stall the others | Merged into `world`'s join phase: **G**; tick split. This settles review 5's rename request: the test goes, and its phase is named for what it holds. |
| `players_limit` (ignored, :1031) | prints a verdict | the players trial's rung | **M**: becomes `world` in measure mode at N players, so the trial's rung is the canonical scenario (trials.json `players`) |
| `players_trial::a_rung_breaks_on_its_budgets_…` | pure | the verdict function | **K** (moves to the harness with the judge, step 5) |
| `drawn::an_edit_is_drawn_within_a_few_frames_of_its_arrival` (:1290) | `REMESH_FRAMES_LIMIT` 4, release only; `SETTLE_FRAMES` 600 | remesh latency in frames | Debug **K** (frame-count guard). The 4-frame limit is **M** `world` (edit-drawn phase). |
| `the_client_view_distance_walked_in_a_straight_line_holds_the_budgets` (:1350 to :1451) | pump count; pump p99 thread CPU (16.7 ms debug, 3 ms release); `out_of_pages == 0`; tick budget; `peak_kbit` on 20 ms wall windows; `wants_refused == 0`, `let_go > 0`; `STEP_LIMIT` walk; printed filled/near seconds, slowest look, input latency | the client's streaming at the view distance | Merged into `world`'s viewer (player 0 walks straight). Counts **K**; pump p99 **K** debug, release **M**; burst **M** plus pacer tests; tick split; waits **G**; prints `report` → **M** |
| `eight_players_join_within_the_budget_as_strangers_and_as_known_players` (:1550) | slowest join ≤ `JOIN_LIMIT` 5 s (wall); `sessions_started == 16` | join to playable (D-CBCY4M2MH23FPM7A) | Merged into `world`'s join phase: **M** join figure (trials.json `join` already budgets it); `sessions_started` **K**; waits **G** |
| `dig::clients_agree_…_dig_and_build`, `…_on_a_lossy_link` (:1687) | settle waits; tick budget | edit consistency | **G**; tick split |
| `dig::eight_players_building_at_every_tick_hold_the_tick_budget` (:1766 to :1768) | 8 s wall; `applied × 4 >= sent × 3`; tick budget; busiest ≤ burst | building at scale | Merged into `world`'s build phase. Check: 60 ticks; **P** every build accounted for: applied + denied (by reason) + unstored + stalled == sent, with only the expected denials; tick split; busiest **M** |
| `dig::eight_players_building_in_view` (ignored, :1788) | tick; standing ≤ steady; building ≤ burst | the same, measured | **M**: it is `world`'s build phase in measure mode; the test goes |
| `mesh_job::bench` (ignored) | prints only | mesh cost | Kept as a micro-bench run by `world.sh --ignored --exact mesh_job::bench`. Not a scenario; asserts nothing. |

### server/tests/scenarios, night.rs, doll.rs

| Test | Assertion | What it protects | Fate |
|---|---|---|---|
| link.rs `a_client_joins_hears_the_ticks_and_leaves_cleanly` (:62) | rate within floor..ceiling via `sent_kbit_per_s_since` (wall) | the tick stream's rate | **P** `kbit_over_ticks` within the same floor..ceiling |
| link.rs (:81) | `busy_wall.count == ticks` | every tick timed | **K** |
| link.rs (:82) | `lateness.percentile(0.5) < tick_period()` | the sim's clock keeps time | **R** from the suite: the clock's logic is held by sim.rs's `Clock` tests on synthetic instants; lateness p50 and p99 are **M** `world` (host health) |
| link.rs | tick budget | tick | tick split |
| walk.rs:172 | `acknowledged < 5 s` | the late input is applied | **R**: the assertion above it already pins the applied tick between the last heard and the one that told of it, which is the property; `pump_until`'s guard catches a hang |
| cache.rs:406 | `started.elapsed() >= patience` | a peer is let go only after its patience | **K**, marked `// wall: guard`: a lower bound on a timer the code owns cannot fail under load |
| cache.rs `LET_GO_WITHIN` 10 s; inputs.rs:16 `PATIENCE` 20 s | `tokio::time::timeout` | that a wait ends | **G** (cache: raised to `HANG_GUARD`; inputs: kept at 20 s, which already sits above a closed session's patience) |
| terrain.rs:52 | sleeps 2 × `WANT_LATENCY` so the centre's answer is in flight first | answer ordering | **P**: send the neighbours' wants once the client counts the centre's answer received but held, not after a sleep |
| night.rs `frames_until(5 ms, 2000)`; `night_falls_on_the_servers_clock` | frame-count guards; sky against the server's tick | the sky in simulated time | **K** (already ticks and frames) |
| keys.rs, handshake.rs, doll.rs | no timing assertions | | none |

### Elsewhere

| Where | Assertion | What it protects | Fate |
|---|---|---|---|
| capi/tests/c_api.rs:723, :866, :1212 "gave up waiting" 20 s; Listener idle 10 s | waits | that a wait ends | **G** `HANG_GUARD` |
| core/src/replica.rs:2345, :2848, :2968 (20 s) | waits | that a wait ends | **G** `HANG_GUARD` |
| core/src/content/cache/tests.rs `START_LINE_WAIT` 30 s | wait | that a wait ends | **G** (already far above normal) |
| core/src/thread_cpu.rs:86 | a 20 ms sleep uses < 17 ms of CPU; spinning uses some | the CPU clock reads CPU | **K**: load only lowers the sleep's CPU |
| core metrics, conditioner, pacer tests; server/src/sim.rs `Clock` tests | synthetic instants | | **K** |
| server/src/sim.rs:1104 | with `Building::Slowly(3 ms)`, `load_overruns > 0` | the sim waits for slow loads | **K**: ticks run back to back, and load only makes the loads slower |
| core/tests/doll.rs, manifest.rs; server/src/actors.rs pillar test | times printed only | | `report` |
| tools/harness/tests/supervise.rs:32 to :37 | waits ≤ 5 s for a file, sleeps 100 ms, then asserts the orphan (`sleep 1`) and the supervisor still live | the supervisor outlives its orphans | **P**: the orphan blocks reading a FIFO that the test opens and closes, so "still alive" is a state the test holds, not a race against `sleep 1` |
| tools/harness/src/wait.rs:232 | a real 1,100 ms sleep, then asserts "waited 0 s" | the wait's arithmetic | **P**: an injected clock in the `Made` host; saves 1.1 s |
| tools/harness/tests/trial.rs | `sleep 4243` sentinel | | none (a sentinel) |
| client/src/ui_test_main.c:44 `CASE_CAP_MS` 10 s; `FRAME_MS` 2 | guard; pace | | **G**; pace |
| client UI cases' frame, load and grace budgets (ui_host.c:113 `thread_cpu_ns`) | thread CPU | the UI's cost | **K** |
| scripts: `timeout 60` in client-test.sh, ui-test.sh, unit-test.sh and window-ui.sh; env.sh `player_join_seconds=30`, `server_log_address` 10 s; frames.sh 120 and 240 s; window-play.sh `hold_seconds` | process guards and holds | that a step ends | **G** as they are. window-play's "playable after …" is printed only. |

### Counts by fate

The inventory has 61 rows. A row can carry more than one fate, so these are rows by mark, not a partition. "Tick split" is counted under both **M** (the wall counters) and **K** (the CPU p99).

| Fate | Rows | Of which tick split |
|---|---|---|
| **M**, a figure in a shared scenario (all in `world`; the drawn client's measures are already outside the suite, in `frame`) | 27 | 10 |
| **P**, a proxy in the suite | 18 | |
| **K**, kept, already host-independent | 31 | 10 |
| **G**, a hang guard | 17 | |
| **R**, removed: link lateness, walk.rs's 5 s, the low-rate test's `elapsed` | 3 | |

Seven rows assert nothing and are only printed (`report`) or are sentinels (none).

Six world.rs tests merge into `world`'s phases:
- four suite tests: walking, opening, join among seven, building at every tick;
- the two ignored measurements: `players_limit` and `building_in_view`.

The joins test and the view distance walked join `world` as phases too. The phases are where their checks live.

## Shared scenarios

There are two canonical scenarios. Each is one piece of code with a check mode (in the suite) and a measure mode (on the reference machine). Variants are the same scenario with other parameters, not new scenarios.

### `world`: the server and its players, headless

| | |
|---|---|
| World | Base content at the 128 m × 48 m view distance. Eight players, the sized count (D-CBCY4M2MH23FPM7A), as in-process `ScriptedClient`s that pump the real core client (meshing included). Player 0 is the viewer, who walks straight. |
| Phases, in order | 1. **join**: four join as strangers, four as known players, the last one among seven idle players. 2. **open**: all eight open their view distances at once. 3. **walk**: diverging walks, with the viewer walking straight. 4. **build**: every player builds at every tick, in view of the others. 5. **desk**: a tick full of edits to fresh chunks, at the desk's cap. 6. **roof**: a roof laid above the interest volume and removed. 7. **edit drawn**: frames from an edit's arrival to its mesh. 8. **leave**. |
| Check mode (suite, debug) | Each phase runs a fixed number of ticks: walk and build 60 each, settle until counters agree. It asserts the phase's counts and the **P** proxies above, plus the coarse thread-CPU tick limit. It prints nothing it asserts on wall time. Target: ≤ 12 s on CI, against 54 test-seconds today for the four suite tests it replaces (CI run 48545518480: 13.8 + 11.7 + about 10.7 + joins). |
| Measure mode (reference machine, release, `--ignored --exact scenario::world`) | The same phases with spans long enough to read a p99: the walk for 10 s and building for 8 s, as today's tests do. It prints one `figure` line per figure, per phase. |
| What it measures | tick: thread-CPU p99, wall p99, `load_overruns`, `missed_ticks`, lateness p50/p99; bandwidth: steady and burst kbit/s per player, up and down; join: to playable, slowest of eight; generation: work p99; the desk: CPU per edit; client: pump p99, remesh frames, input latency; memory: the server's block total stated at its freeze (D-NQZOY45L24TQMRQ7). |
| Budget source | D-CBCY4M2MH23FPM7A: tick 8 ms p99; 256 kbit/s steady and 8 Mbit/s burst; join 5 s; the pump's 3 ms share. `load_overruns` and `missed_ticks` are held to 0 by the same decision's Consequences. Remesh is held to 4 frames, today's release bound (green-ci, 2026-12-07). |
| Variants | `players=N` is the players trial's rung (trials.json `players`), replacing `players_limit`. The phases run in the order given, so a rung is the same world at another count. |

### `frame`: the drawn client

| | |
|---|---|
| World | The standing frame scenario as it is (scripts/frame.sh, frames.sh): one long visit in the windowed client. Its header already says "each slice that draws something adds it here at the count play has". |
| Check mode | The suite's drawn steps (`window without assets`, `window ui`, `window play`) and CI's Scenarios step, software-drawn. They check that it draws and ends clean. None of them asserts a time. |
| Measure mode | `frame-unsynced`, then `ui-screen`, on the reference machine's display and GPU (D-NBONQOCRU2UWE2FN). |
| What it measures | GPU p99; main-thread CPU p99; the most any system takes; resident and GPU memory; first frame; connect to playable; the UI's cost with a screen up (ui-screen). |
| Budget source | D-CBCY4M2MH23FPM7A, through the budgets the trials already read (tools/harness/trials.json `budgets`: gpu.p99, frame.p99, system.max, actors.gpu-share, resident, gpu-memory, join). |
| Variants | The view trial's rungs (`frame-unsynced trial-view-<m>`) and the actors trial's (`crowd <n>`) are this scenario at another view distance or crowd. They stay trials. They are not run per merge. |

**Memory and load time** are measured inside the two scenarios, not in a third:
- the server's frozen block in `world`;
- the client's resident and GPU memory, first frame and join in `frame`.

**bench** (scripts/bench.sh) measures one long visit's tick and bandwidth with "the budgets … not set yet". `world` measures the same things, judged, so bench is retired once `world`'s measured run is in Evidence (PLAN step 5).

### How a feature adds a measure

A feature that changes the world or the client adds to the scenario it touches. It doesn't add a new test.

- **A phase or a step inside one.** A phase is a function on the scenario's shared state (`support::world::World`: the server, the eight players, and counters before and after). It returns its checks and its figures. It runs in both modes, so its correctness check and its measurement are the same lines.
- **A figure** is a line from `report("phase.kpi", value, unit)`. A budget for it is one entry in the budgets file, with the decision that sets it as its `ref`. A figure with no budget is recorded and compared, but not judged.
- **What drawing adds** goes into `frame`'s content set or visit at the count play has, as frame.sh says today.

A new scenario, or a new server-starting test in server/tests, says in its doc comment why no phase of `world`, or no part of `frame`, could hold it. Typical reasons are a server configured differently (a pushback window, an outbox size, a stream rate) or a fault injected into one connection. Review checks this (AGENTS.md, below).

### How the checks share setup with the suite

nextest runs each test in its own process (D-LBWFFPODJ6TRMWGB), so tests can't share a server. The sharing is within one test: `world` in check mode is one test that runs the eight phases on one server and eight clients. Today five tests do this, each with its own. The cost of the story form, and how it is held:
- **A failure aborts the rest** (L-EDBQ3FABVUVCSD5K). The panic names the phase, and nextest names the test. A fix then finds the next failure, as world.sh's log already warns.
- **One long test is the critical path.** nextest starts it first (priority 10 for mork-server today). If it passes 12 s on CI, it splits into `world::meet` (join, open, walk, leave) and `world::change` (build, desk, roof, edit drawn), two tests on the same setup.

## The measured run

- **Command.** `mise run deploy <unit> scenarios`. deploy builds the bundle on the build host (`build.sh linux --bundle`, which already builds the release world-test, D-OYBWMZNHOF2TQXQH) and ships it to the reference machine. It builds nothing there (D-RU5OXNOXJ2EKDEIZ, D-ZPKOLVF6FK4D3ZIK). The new bundle run `scenarios` (scripts/bundle-run.sh's lists, `scripts/scenarios.sh`) runs, in order:
  1. `world.sh --ignored --exact scenario::world`;
  2. `frame-unsynced.sh`;
  3. `ui-screen.sh`.

  Each runs under its own stamp, as each does today.
- **The lock.** `scenarios` is a measurement (budget.sh's `budget_run_measures`) and goes through the existing gate:
  - It waits for a quiet reference machine without the lock, then takes `MORK_DEPLOY_LOCK` exclusively for the whole run.
  - Each script finds itself measured and does not wait again, as a trial's rungs do today.
  - A void part makes the run void (exit 3), and it is run again (D-V5L3RY3OGNJDL3DT).
- **Judging.** `harness scenarios judge <run folder>` does three things:
  - reads every `figure` line and the frame runs' figures (logs.rs already parses those for the trials);
  - judges them against one budgets file, `tools/harness/budgets.json`, which is trials.json's `budgets` moved out and extended with `world`'s figures (tick.p99, steady, burst, join, pump.p99, remesh.frames, load-overruns, missed-ticks), so the trials and the scenarios read the same limits;
  - writes `report.json` and `report.md` beside the stamps.

  Over budget fails the run (exit 1).
- **Recording.** deploy brings the logs back (`harness logs-hold` checks the stamps). Then `harness scenarios record` appends the report to a results store, keyed by the stamp's machine, the code identity (D-RD4M4XKIL3AKTVZI) and the commit:
  - Where (owner question 1): an orphan branch `results` on origin, the LAN Gitea, holding `scenarios/<machine>/<date>-<commit>.json`.
  - Why there: it is durable, unlike a deploy's run folder, which the next run of the same name overwrites (L-F6CYOPBOJF6EGS23); it is versioned with the code it measured; and it is readable from any checkout with `git fetch origin results`.
  - It is not pushed to GitHub, because stamps name the machine.
- **Comparing.** `harness scenarios compare` reads the newest valid (not void) record for the same machine and scenario parameters, and prints each figure's change. For the rules that follow, a figure is worse when it moves against its budget: higher for time, bandwidth and memory. Each figure gets one verdict:
  - **over budget**: fails the run;
  - **regressed**: the figure is worse than that previous run by more than the larger of 15 % for times or 5 % for bytes, memory and counts, and the run-to-run spread recorded for that figure (the minimum and maximum of its last five valid runs). It is named in the report and in the merged unit's `perf:` line, which must explain it or file a backlog item. It doesn't fail the run (owner question 3).
  - **steady** or **improved**.

  Quiet runs on the reference machine read tight (tick CPU p99 4.86 to 4.88 ms over the desk cap's runs, B-5MJ655G37MPYXPNP), so 15 % sits well above their noise.
- **When.** After every merge to main, the lead starts it in the background once main is pushed. It doesn't hold the next merge, and its result goes on the project's drive log line for that merge. Why per merge:
  - A regression names one merge, not a batch.
  - Old commits can't be measured on the reference machine later (L-FXJDTYU3CTE6LPPL), so the comparison has to happen at the time.

  The cost is one bundle build on the build host and an estimated 6 to 10 minutes on the reference machine, mostly `world`'s spans and the frame visit. Step 5 measures it.

  If runs queue behind the lock, or one is void, the next merge's run covers the range and the report names every commit in it. Nightly would be cheaper, but a regression found there names up to a day of merges with no way to measure them apart.

## Growth visibility and the rule for adding a test

- **Per-test times.** nextest writes JUnit (`[profile.default.junit]` in .config/nextest.toml), which records every test's time. `harness suite-times <junit> [--against <main's junit>]` prints:
  - the total test-seconds, its change against main, and the count of tests;
  - the 10 slowest tests, each with its change against main;
  - the tests added and removed, by name, with their times;
  - any test over its allowance of 5 s, which is listed by name (owner question 4).

  The time a merged test costs is the first thing a reader sees.
- **Where a reviewer sees it.**
  - CI's linux job uploads its junit as an artifact and fetches the one from main's latest green run (`gh run download`, reading CI only). It writes the comparison to the job summary, which the lead reads on the dispatched run before every merge (AGENTS.md Drive, ci).
  - test.sh prints the same at the end of a local run, against the last main junit it fetched.
  - The lead copies the first lines into the drive log line for the merge.

  CI against CI compares like with like, one runner class against the same class. The build host's runs at load 11 to 34 would not.
- **The rule** (AGENTS.md, new section "Adding a test"):
  1. A module's behaviour is tested by unit tests in the module, with no server.
  2. Behaviour that needs a server and players extends `world` with a phase or a step in one; what needs drawing extends `frame`.
  3. A new server-starting test says in its doc comment why no phase could hold it.
  4. No test asserts on wall time: performance is a `figure` with a budget, judged in the measured run, and the check refuses the rest.
  5. A unit's Evidence for a performance claim is its measured run's report, not a test.
- **How review checks it.**
  - The unit review's brief carries the `suite-times` output and asks, for each new test, whether it extends a scenario and, if it doesn't, whether its reason holds.
  - A fifth item in AGENTS.md's overarching review reads the drive log's growth lines since the last review: tests added against scenarios extended, test-seconds trend, and tests over their allowance. Each drift is a finding.

## CI after the change

CI's job stays the same: check, `mise run test` (MORK_CI=1), pinned assets, the Scenarios step, and the windows cross-build. What changes:
- **The 105 s hold on the undrawn steps goes.** That is `CI_TEST_BUDGET_SECONDS` and `budget_hold`, under MORK_CI. It judges a shared runner's speed, the thing this design removes from the suite, and the build host's measured run already holds the whole suite to 120 s (task/suite-stamp, D-4DCUEZRCVRYPM5K4). CI keeps printing the suite's time and the step times, and adds the `suite-times` summary. Owner question 2 weighs keeping it as a tripwire instead.
- **The 120 s for the whole suite stays,** judged only on the build host's measured run, which is task/suite-stamp's, at each overarching review and milestone measure.
- **Two guards stay:**
  - nextest's `terminate-after` (120 s a test);
  - the jobs' `timeout-minutes` (linux 24, windows 9).

## Draft decision

Title: **The suite asserts only what holds on any host; performance is judged in the shared scenarios on the reference machine, and a feature extends a scenario before it adds a test**

Importance: structural. It shapes every unit's tests and its performance account. It touches no cornerstone, but it leans on D-276Z5EFVMZJ73CIW's per-build determinism for its simulated-time proxies.

Amends:
- **D-4DCUEZRCVRYPM5K4:** its CI bullet. CI holds no time; it shows the suite's growth against main at every merge. Its 120 s on the build host is unchanged.
- **D-CBCY4M2MH23FPM7A:** its Consequences. `load_overruns` and `missed_ticks` are figures in `world`'s measured run, no longer assertions in `assert_tick_budget`, and B-LCRKFUSRH743OFQ5's "the cost" sentence goes.

It supersedes nothing. D-RST3TMLDWCF77PJZ (opt-level 2 in dev) keeps its reason, build-and-run speed, but stops carrying the suite's timing bounds. Only the coarse debug CPU limits still lean on it, and owner question 5 asks about those.

> ## Context
> The suite did three jobs: the correctness gate, a performance gate through wall-clock bounds, and each unit's proof by a new test. The bounds failed on the shared build host (load 11 to 34; 3 to 7 failures a suite) and on CI (`a_join_among_seven_idle_players_misses_no_tick`, twice in three runs), while a pass on either proved nothing about the reference machine (D-RU5OXNOXJ2EKDEIZ). Proving each unit with a test grew test code by 19 k lines and the suite to its 120 s (owner, 2026-12-10).
>
> ## Decision
> - The correctness suite asserts counts, outcomes in simulated time, and thread CPU time against coarse limits. A count is read after an event that the code under test emits once the counted work is done, never after a quiet window or at an arbitrary moment. A wall reading in test code is a hang guard far above normal or a printed figure. `mise run check` refuses the rest.
> - Performance is judged in two canonical scenarios, `world` (the server and eight headless players) and `frame` (the drawn client). Each is one piece of code that runs in a check mode in the suite and a measure mode on the reference machine. Their figures are judged against one budgets file, recorded with the run's stamp (D-RD4M4XKIL3AKTVZI) and compared with the previous valid run there. `mise run deploy <unit> scenarios` runs them, after every merge to main.
> - A feature extends a scenario, with a phase, a step or a figure, before it adds a test. A new server-starting test says why no phase could hold it. Every merge shows the slowest tests and the tests added against main, and the overarching review reads the trend.
>
> ## Why
> A bound that measures the scheduler fails on load the test doesn't own and teaches reruns (L-2F3F3OPZ7SQ2PKS6). One setup run in two modes makes the measured path the cheaper one to extend, so the right thing is also the easy one. Comparing run to run catches a regression the budget's headroom would hide.
>
> ## Consequences
> - Most budget breaches show only after the merge, in that merge's measured run, so that run must happen.
> - The release limits leave the debug suite.
> - The world check is one long test whose panic ends its later phases.
> - The trials' rungs are the scenarios at other parameters.
> - A regression flagged but not failed is answered in the unit's `perf:` line.
>
> Refs: server/tests/support/mod.rs#HANG_GUARD, server/tests/support/world.rs, scripts/scenarios.sh, tools/harness/budgets.json, tools/harness/src/scenarios.rs, scripts/check.sh, .config/nextest.toml, .github/workflows/ci.yml.

## task/suite-stamp (U-2RO7LTGYAKJ2YYUK)

Kept as it is.
- **It owns** the whole suite's 120 s, judged on the build host by a measured run: the governor stamp, the 7 % share, the wait for quiet and the void verdicts. This design changes none of that.
- **This slice removes** the tests whose wall bounds fail or void its runs, which helps its judged run pass. It also adds per-test visibility, which suite-stamp doesn't cover.
- **Its open step stays the owner's:** `drive-calls/deb15-powersave.sh`, then a judged run. That step doesn't wait on this slice.
- **The one overlap** is the suite's time line in test.sh, where `suite-times` prints next to suite-stamp's verdict. Step 6 adds it there without changing the verdict.

## Alternatives considered

- **Keep the wall bounds but judge them only on a measured run (void under load).** This was the first option on drive-calls/2026-12-10-world-bounds. It keeps the bounds in a debug build on the build host, which still isn't the reference machine, and it keeps the suite as the place a unit proves performance. The owner reframed away from it.
- **Raise every bound for headroom.** This is cheap, but a 2× bound already flaked (`STEP_LIMIT`), and loose wall bounds prove nothing either way.
- **A stepped sim clock for tests, so every outcome is in simulated time.** This is the most deterministic option, but it is a change to the server's runtime: the sim, the network and the generation threads would all have to agree on a fake clock. Ticks counted and bytes per tick get most of the value without it. It is kept as a backlog candidate if a count proxy flakes.
- **One measured scenario per budget,** today's direction: bench, frame, ui-screen, world.sh with the scenario tests, and trials. That is how the set grew to eleven measurement runs (bundle-run.sh's `measurements`). Two scenarios with phases and variants hold every budget in D-CBCY4M2MH23FPM7A.
- **Results in the repo's main tree.** That would put a commit on main for every merge. The alternatives, an orphan branch or the dert shelf, are owner question 1.

## Risks & open questions

**Risks**
- **Budgets unguarded between steps.** Step 3 takes the release limits out of the suite, which runs debug and doesn't check them anyway, before step 5's measured run judges them. They stay asserted in the release `world.sh` until step 5 replaces it (PLAN), so the reference machine's runs never lose a check.
- **A proxy that is less deterministic than it looks.** `stalled_walking` and the build accounting depend on when inputs reach the sim. If one flakes, it moves to **M** rather than gaining slack. That is recorded per row above.
- **The story test as the critical path.** The split is pre-planned above.
- **The measured run is skipped when it is inconvenient.** The drive log line for a merge carries its result or "pending", and the overarching review counts merges with no run.

**Open questions for the owner** (recommended option first, each with its reason)
1. **Where the scenario results live.**
   - (a, recommended) An orphan branch `results` on origin (LAN Gitea), not pushed to GitHub. It is versioned with the code, any checkout reads it, and the machine's name stays off the public repo.
   - (b) A `scenarios/` folder in the dert shelf. It is already pushed, but it is per host and meant for sheets.
   - (c) Under .work on main: a commit on main for every merge.
2. **CI's 105 s hold.**
   - (a, recommended) Drop it; CI shows times and growth, and the build host judges the 120 s. It is a wall bound on a shared runner, exactly what leaves the suite.
   - (b) Keep it as a tripwire, raised to 150 s.
3. **What a regression does.**
   - (a, recommended) A figure worse than the previous valid run by more than 15 % for times, or 5 % for bytes and memory (or its recorded spread, if larger), is flagged, and the unit's `perf:` line must answer it. Only a budget breach fails. A threshold failure on a quiet but still noisy machine would bring the reruns back.
   - (b) A regression fails the run.
4. **The per-test allowance.**
   - (a, recommended) 5 s on CI, with tests over it listed by name at every merge; it doesn't fail. It makes slow tests visible without a new wall bound.
   - (b) It fails CI.
5. **The coarse thread-CPU limits in debug** (the tick at its period, generation at 100 ms, the pump at a frame).
   - (a, recommended) Keep them. They are CPU time, which the owner allows, never seen to flake, and they catch an order-of-magnitude regression before the measured run. Their cost is a coupling to D-RST3TMLDWCF77PJZ's opt-level 2.
   - (b) Remove them, so the suite holds no time at all.
