---
phase: finalize
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - '`night::a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit` (`server/tests/night.rs#a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit`) is folded into a `capi`/`core` unit test or `server/tests/night.rs#every_client_sees_the_glowstick_wielded_and_night_hunt`, and its entry in `server/tests/servers.txt` is removed (~3.3 s saved).'
  - Measured suite run on the measuring host (`mise run suite-measure`) confirms the headroom recovery.
  - night's partial-frame test runs without a server of its own, and its servers.txt entry is gone
  - the counted suite on the measuring host has at least 10 s of headroom under its 151 s budget, from folds that keep every guarantee
---

# task/suite-headroom

## Purpose
Win back suite headroom before predict-build's tests land: the counted suite is at 147 s of 151 (review 46)

## Scope
In:
- Fold `night::a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit` into a `capi` test with `StubServer` and remove its `server/tests/servers.txt` entry.
- Rank and fold redundant server-starting tests whose reason no longer holds against existing shared scenarios (`AGENTS.md`, Adding a test) until the suite shows ~10 s less wall time than `main` on the build host, keeping every guarantee and verifying each fold fails against a broken version.

Out:
- Changing the suite budget or measuring-host run (the lead takes `mise run suite-measure`).
- Dropping any guarantee or altering `scenario::world` measured workloads.

## Context & constraints
- Counted suite at `9150e86b`: 147 s of 151 s budget (64 s `rust tests`, 301.1 test-seconds; `world::crowd` 36.9 s + `world::viewer` 14.4 s = 51.3 s sequential in `test-group = world`, with `viewer` holding 5 of 6 slots).
- Build host baseline at `cb891096`: 120 s suite (53 s `rust tests`, 243.6 test-seconds; `world::crowd` 26.74 s + `world::viewer` 13.64 s = 40.38 s). Cutting ~45–55 test-seconds from non-`world` server tests brings `rust tests` down to the `crowd + viewer` floor (~10–12 s wall time saved on both hosts).
- Keep any `#symbol` referenced by `.work/decisions/` or `.work/learnings/` resolving (as phase functions when folded).

### Ranked server-starting fold candidates (build host baseline test-seconds)
1. `night::a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit` (0.36 s; ~3.3 s CI) -> `capi/tests/c_api.rs` (`StubServer`, `events: 1`); reason failed because `test` content already has the glowstick light and `c_api.rs` already exercises 1-event pumps.
2. `night.rs` sky and hand tests (`night_falls_on_the_servers_clock` 5.12 s, `the_clients_sky_is_the_servers_at_every_tick` 2.22 s, `every_client_sees_a_change_of_hand` 0.56 s, `a_hand_of_an_empty_slot_empties_the_hand` 0.41 s, `a_hand_past_the_kit_ends_the_session_with_the_detail_in_the_log` 0.21 s, `a_new_character_spawns_with_the_kit_and_its_first_slot_wielded` 0.17 s; ~8.7 s total) -> `night.rs#every_client_sees_the_glowstick_wielded_and_night_hunt`, which already starts a `test-nightfall` server at noon and waits for dusk/nightfall.
3. `world.rs` pushback, pacing, edit-budget, and limit tests (`a_client_that_asks_faster_than_the_sim_takes_waits_on_its_stream_and_is_still_served` 3.01 s, `a_pushed_back_client_is_served_when_one_answer_takes_longer_than_a_tick_to_pace` 1.94 s, `edited_chunks_are_served_through_fewer_buffers_than_answers` 1.82 s, `a_tick_full_of_edits_to_fresh_chunks_holds_the_budget` 0.46 s, `a_client_that_leaves_while_pushed_back_frees_its_seat` 0.30 s, `scenarios/terrain.rs#a_chunk_whose_neighbours_are_refused_is_meshed_without_them` 0.31 s; ~7.8 s total) -> shared `world.rs` servers with the same configs.
4. `allocation.rs` seat-reuse and content-fetch tests (`a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads` 5.97 s, `a_join_fetches_the_content_once_and_the_joins_after_take_it_from_the_cache` 0.21 s) -> `steady_ticks_allocate_nothing_on_the_sim_and_generation_threads` (already paid the 120-tick warm-up) and `serving_content_allocates_nothing_on_the_sim_and_generation_threads` (same `test-skewed` server).
5. `doll.rs` standing-height and two-watcher strike tests (`a_watcher_draws_the_standing_walkers_doll_on_its_floor_as_tall_as_its_box` 2.25 s, `two_watchers_see_a_place_and_a_break_start_on_the_tick_the_edit_lands_and_alike` 3.17 s) -> `a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch` (exact same `test-doll` laying-desk server and laid floor).
6. `scenarios/walk.rs` clean-link tests (`two_clients_see_each_other_move_and_leave` 2.61 s, `a_player_walks_up_a_ledge_of_a_voxel_and_stands_on_it` 2.11 s, `an_input_that_comes_late_is_applied_at_the_next_tick_and_one_too_far_ahead_is_refused` 0.41 s) -> `a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall`.
7. `scenarios/keys.rs` rejoin/takeover/trust and `night::a_replaced_character_starts_with_the_spawn_kit` (~3.1 s) -> shared `keys.rs` scenarios.
8. `scenarios/handshake.rs`, `scenarios/inputs.rs`, `scenarios/cache.rs`, `scenarios/link.rs`, `interest.rs` (~6.5 s total) -> shared servers per scenario file.

### Origin
Promoted from backlog: B-4VDZZNUIRAN3L36H Suite headroom: fold night partial-frame test

### Why
Overarching review 45 (finding 11): the counted suite on the measuring host is back to 149 s of its 151 s budget, measured before `each-way-100` was dropped (2 s / 1.3% headroom; `review-overarching-2026-12-13-suite-measured.md`). `night::a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit` (`server/tests/servers.txt:102`) adds a standalone server (~3.3 s) that no longer holds under `AGENTS.md` Adding a test.

### Done-when
- `night::a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit` (`server/tests/night.rs#a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit`) is folded into a `capi`/`core` unit test or `server/tests/night.rs#every_client_sees_the_glowstick_wielded_and_night_hunt`, and its entry in `server/tests/servers.txt` is removed (~3.3 s saved).
- Measured suite run on the measuring host (`mise run suite-measure`) confirms the headroom recovery.

### Notes
- predict-walk task 2 dropped `each-way-100` (d0e41cac, about 15 s of suite time); predict-build's PLAN and DESIGN name `rtt-100` alone since 43c1a7ac.
- `B-4SWJ5N2RWJ2GKI2X` (batching single-voxel `Way::lay`) further trims `scenarios::walk`.
- Remember `AGENTS.md` Adding a test item 5: enforce pre-merge `mise run suite-measure` when a unit lengthens non-Rust steps (which grew +2 s across `measurement glue`, `rust doc tests`, and `window play` in review 45's range).


## Next
Force-push `task/suite-headroom` (rebased onto `main` with all review findings fixed and extra critical-path cuts) and hand off to the lead for CI dispatch, re-review, and the counted `mise run suite-measure` on the measuring host.

## Evidence
- Local checks on the build host (rebased onto `main` at `29aa2e66`, with review fixes and critical-path cuts):
  - `mise x -- mise run check`: passed in 21 s (budget 60 s).
  - `dp check`: `ok (1 root)`.
  - `server ledger`: `server/tests/servers.txt` has 51 server-starting tests (47 removed vs `cb891096`; +1 `world::predicted_walk::route` from `main`, 7 post-2026-12-10 entries with reasons).
  - `mise x -- mise run test` (unmeasured, build host): **79 s** suite (down from 107–120 s on `main`, -28 to -41 s):
    - `rust tests`: **41 s** (1064 tests, **199.9** test-seconds vs 235.3–243.6 on `main`; `world::viewer` 9.9 s starting at 0.0 s, `world::crowd` 25.3 s starting at 9.9 s with 0.0 s drain gap).
    - `window without assets`: **6 s** (down from 14 s).
    - `window ui`: **4 s** (down from 15 s on build host / 31 s on measuring host).
    - `window play`: 5 s; `measurement glue`: 4 s; `client linux`: 6 s; `client asan`: 5 s; `unit asan`: 2 s; `ui asan`: 2 s; `prune builds`/`rust doc tests`/`unit linux`/`ui linux`: 1 s each.
- Review fix pass (Musts 1–3, Shoulds 1–3, Nits 1–3):
  - Must 1 (`server/tests/world.rs#a_low_stream_rate_holds_for_a_client_that_asks_for_everything_at_once` & `a_client_past_its_limit_is_refused_the_extra_chunks_and_stays_while_the_others_are_unaffected`): moved `chunk_answers_in_flight = 1` (single chunk buffer with `answers_in_flight > 1` on edited chunks) into `a_client_past_its_limit_...` (disconnecting `greedy`/`modest` cleanly before `a_chunk_whose_neighbours_are_refused_is_meshed_without_them`), and sized `a_low_stream_rate_...` to `TICK_HZ = 30`, `input_ring = 12`, `(answers_in_flight, chunk_answers_in_flight) = (12, 12)` so unpaced streaming finishes in ~4 ticks (~0.27 s) well below `spaced` (~0.68 s) while 48 simultaneous wants still fill the ring and pace across ticks. Broken-version checks: making `server/src/pacer.rs#Pacer::time_of` return `Duration::ZERO` failed (`the stream took 266.18366ms, less than the pacer spaces it by, 678.542ms`); making `server/src/stats.rs#want_pushed_back` a no-op failed (`the ring never filled, so pushback was not exercised`).
  - Must 2 (`server/tests/scenarios/keys.rs#a_player_who_comes_back_stands_where_they_left_and_a_new_player_at_the_spawn`): parameterized `walk_away` and `lift_into_pitched_flight` by `facing: u16`; session 2 now walks to a distinct ground point `taken_from` (> 2 m from `left`) with `TAKEN_FACING = 0x8000` before pitched flight and takeover, checking `restored(&mut second, &taken_from)`, `distance(&taken.position, &taken_from.position) < 1e-3`, and `distance(&new.position, &taken_from.position) > 1.0`. Broken-version check: skipping `self.characters.keep` when `lane.is_superseded()` in `server/src/sim.rs#Sim::take_asks` failed (`the player came back elsewhere horizontally: (0, 4.731079)`).
  - Must 3 (`server/tests/night.rs#every_client_sees_the_glowstick_wielded_and_night_hunt`): moved `carrier.load_actors()`, `carrier.begin_world(&WATCHER)`, `every_client_sees_a_change_of_hand`, and `a_hand_past_the_kit_ends_the_session_with_the_detail_in_the_log` after `run_night_hunt_phases` (waiting for hunter despawn on `watcher` and restoring `choose_hand(&mut carrier, 0)` first); polled `JoinHandle::is_finished()` while calling `check_sky` inside `night_falls_on_the_servers_clock` and pumped `check_sky(b.view())` while waiting for A to stop. Under-load check: 10/10 passed running 3 parallel instances concurrently alongside the full 1064-test workspace suite (`suite_status=0`).
  - Should 1 (`server/tests/world.rs#an_edit_costs_the_tick_no_more_than_its_share_of_the_budget`): snapshotted `before_burst = server.stats().busy_cpu`, computed `burst = stats.busy_cpu.since(&before_burst)`, printed it, and asserted `burst.percentile(0.99) <= support::tick_p99_limit(TICK_HZ)` alongside `assert_tick_budget`.
  - Should 2 (`server/tests/world.rs#dig::run_on`): snapshotted pre-`dig` column states across the 5x5 column window after `stand_and_follow` and asserted at least one touched column's `version` advanced past its pre-`dig` state.
  - Should 3 (`server/tests/scenarios/inputs.rs#refused_as_a_breach`): added `what: &str` case labels for all 7 folded breach cases and formatted `{what}` into every assertion/wait message.
  - Nit 1 (`server/tests/interest.rs`): subtracted `let_go_before` from `let_go_walking` and the printed total.
  - Nit 2 (`server/tests/scenarios/handshake.rs`): anchored content-decline wait to `declined_before + 2`.
  - Nit 3 (`STATE.md`): reconciled Fold 5–7 running `servers.txt` counts to the 7-test Fold 5 count and refreshed `## Next`.
- Extra critical-path cuts (targeting <= 136 s on the measuring host from 143 s):
  - `scripts/window-ui.sh` (`trusted` & `forget`): pass `--content "$short_view_distance"` (same `short-view-distance` overlay already used by `window-smoke.sh`, `window-play.sh`, and `client-test.sh` — alters only `client.json` `view_distance`, keeping shared content digest, UI mod, assets, trust, and devtools identical). Cuts `window ui` from 14.8 s -> 3.6–4 s on build host (~31 s -> ~6 s, ~25 s saved on measuring host).
  - `scripts/window-smoke.sh`: close cleanly via `window_close` once `ended_shots >= 2` (`near` and `far` shot and culled after session end) instead of flying `horizon` and `cave` (8 s wall-clock drawing 0 quads at short view distance). Cuts `window without assets` from 14.2 s -> 6 s (~8 s saved on both hosts).
  - `server/tests/world.rs#crowd`: run `crowd.gather()` + `phase("hunt", ...)` before `phase("walk", ...)` on the existing 8-player crowd instead of tearing down and spawning/seating/opening a second 8-player `hunters` crowd (`scenario::world` untouched). Cuts `world::crowd` by ~2 s on build host (~4–5 s on measuring host).
  - `.config/nextest.toml` (`profile.suite`): give `world::viewer` `priority = 25` (above `world` group's `priority = 20`) while keeping `test-group = "world"` (`max-threads = 1`) and `threads-required = 5`. Starts `viewer` at `t = 0.0 s` with zero drain wait and starts `crowd` immediately as `viewer` exits alongside 5 parallel slots, saving ~5–8 s on `rust tests`.
- Fold 1 (`night::a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit` -> `capi/tests/c_api.rs#a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit`): removed `server/tests/servers.txt` entry (97 -> 96) and unused `ScriptedClient::start_taking_events`. Reason no longer held because `test` content already has the glowstick light and `c_api.rs` already drives `StubServer` with `MorkPumpLimits { events: 1, .. }`. Saved ~0.20 s on the build host (0.36 s -> 0.16 s, ~3.3 s CI) with no server started. Broken-version check: re-introducing the duplicate `self.light_actor` call in `capi/src/state.rs#show_own_word` failed deterministically on frame 2 (`assertion left == right failed: a light went out inside frame 2: left: [0], right: [0, 1]`).
- Fold 2 (`night::night_falls_on_the_servers_clock`, `night::the_clients_sky_is_the_servers_at_every_tick`, `night::every_client_sees_a_change_of_hand`, `night::a_hand_of_an_empty_slot_empties_the_hand`, `night::a_hand_past_the_kit_ends_the_session_with_the_detail_in_the_log`, `night::a_new_character_spawns_with_the_kit_and_its_first_slot_wielded` -> `night.rs#every_client_sees_the_glowstick_wielded_and_night_hunt`): removed 6 `server/tests/servers.txt` entries (96 -> 90). None needed a standalone server because `every_client_sees_the_glowstick_wielded_and_night_hunt` already starts a `test-nightfall` server at noon, checks glowstick spawning/lighting, and waits for dusk/nightfall; `the_clients_sky_is_the_servers_at_every_tick` kept as a phase function for `D-GYSU6IRHWRKW2AAF`'s ref. Walkway laying and player positioning overlap with the dusk watch, saving ~8.0 s net in `mork-server::night` (`30.40 s` -> `22.6 s`, `every_client_sees_...` at `19.0 s`). Broken-version checks: breaking `capi/src/state.rs#sky` failed in `night_falls_on_the_servers_clock` (`the sky at tick 34 is the server's`); dropping `actor.wielded` updates in `server/src/sim.rs` failed in `every_client_sees_a_change_of_hand` (`the carrier's own view says it: left: 3, right: 1`); altering the protocol-breach log text in `server/src/session.rs#carry_inputs` failed in `a_hand_past_the_kit_ends_the_session_with_the_detail_in_the_log`.
- Fold 3 (`doll::a_watcher_draws_the_standing_walkers_doll_on_its_floor_as_tall_as_its_box`, `doll::two_watchers_see_a_place_and_a_break_start_on_the_tick_the_edit_lands_and_alike` -> `doll.rs#a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch`): removed 2 `server/tests/servers.txt` entries (90 -> 88). All three used the identical `test-doll` laying-desk server and laid floor, and the standing height check reused the exact 20-tick `STILL` phase already run. Saved ~3.4 s net in `mork-server::doll` (14.17 s -> 10.75 s). Broken-version checks: shifting `pose.root[1]` by `+0.1` in `core/src/actors/compose.rs` failed (`the soles stand on the floor: 8.6 against 8.499023`); dropping `actor.last_build` in `server/src/sim.rs` failed (`each watcher sees the Place`).
- Fold 4 (`allocation::a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads` -> `allocation.rs#steady_ticks_allocate_nothing_on_the_sim_and_generation_threads`): removed 1 `server/tests/servers.txt` entry (88 -> 87). The standalone test paid a second 120-tick (4.0 s) warm-up when `steady_ticks` already runs two warmed-up clients on the same server (`a_join_fetches_the_content_once_and_the_joins_after_take_it_from_the_cache` was kept standalone after testing showed QUIC draining after `serving_content` made folding it slower). Saved ~4.2 s net (`18.32 + 5.97 = 24.29 s` -> `20.09 s`). Broken-version check: adding a heap allocation in `server/src/sim.rs#Sim::admit` failed in the folded phase (`a seat's leave or join allocated on a thread that owns the world: left: (6, 4), right: (5, 4)`).
- Fold 5 (`world.rs` + `scenarios/terrain.rs`): folded 7 server-starting tests into sibling `world.rs` scenarios (`servers.txt` 87 -> 80):
  - `a_client_that_asks_faster_than_the_sim_takes_waits_on_its_stream_and_is_still_served` (3.01 s) and `a_pushed_back_client_is_served_when_one_answer_takes_longer_than_a_tick_to_pace` (1.94 s) -> `a_low_stream_rate_holds_for_a_client_that_asks_for_everything_at_once` (2.30 s -> 2.28 s).
  - `edited_chunks_are_served_through_fewer_buffers_than_answers` (1.82 s) and `scenarios::terrain::a_chunk_whose_neighbours_are_refused_is_meshed_without_them` (0.31 s) -> `world::a_client_past_its_limit_is_refused_the_extra_chunks_and_stays_while_the_others_are_unaffected` (0.28 s -> 0.85 s), removing `server/tests/scenarios/terrain.rs`.
  - `a_client_that_leaves_while_pushed_back_frees_its_seat` (0.30 s) -> `a_pushed_back_client_s_inputs_arrive_in_time_and_its_builds_apply` (1.90 s -> 2.32 s).
  - `a_tick_full_of_edits_to_fresh_chunks_holds_the_budget` (0.46 s) -> `an_edit_costs_the_tick_no_more_than_its_share_of_the_budget` (3.46 s -> 4.16 s).
  - `dig::clients_agree_on_every_chunk_after_players_dig_and_build` (1.59 s) -> `clients_agree_on_every_chunk_after_edits_on_a_clean_link` (1.97 s); `dig::clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link` kept standalone after measuring lossy `end_world`/`begin_world` churn (`14.4 s` folded vs `4.5 + 4.5 = 9.0 s` separate).
  - Broken-version checks: making `server/src/pacer.rs#Pacer::time_of` return `Duration::ZERO` and making `server/src/stats.rs#want_pushed_back` a no-op both failed `a_low_stream_rate_...`; removing `neighbour.refused.is_none()` in `core/src/replica.rs` failed `a_client_past_its_limit_...` (`not done within 600 frames`).
- Fold 6 (`scenarios/walk.rs`, `scenarios/keys.rs`, `night::a_replaced_character_starts_with_the_spawn_kit`, `interest.rs`): folded 8 server-starting tests into sibling scenarios (`servers.txt` 80 -> 72; ~6.6 s saved):
  - `walk::two_clients_see_each_other_move_and_leave` (2.61 s), `walk::a_player_walks_up_a_ledge_of_a_voxel_and_stands_on_it` (2.11 s), and `walk::an_input_that_comes_late_is_applied_at_the_next_tick_and_one_too_far_ahead_is_refused` (0.41 s) -> `walk::a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall` (`16.41 s` -> `12.69 s`; ~3.7 s saved).
  - `keys::a_player_who_joins_from_a_second_client_takes_their_character_over` (2.38 s) -> `keys::a_player_who_comes_back_stands_where_they_left_and_a_new_player_at_the_spawn` (`4.90 s` -> `4.3 s`).
  - `keys::a_new_server_is_asked_about_once_and_then_joined_on_its_pin` (0.22 s) and `keys::a_server_the_player_does_not_trust_is_never_joined_and_is_asked_about_again` (0.13 s) -> `keys::a_server_that_comes_back_with_another_key_is_refused_without_a_question` (`0.73 s` -> `0.55 s`).
  - `night::a_replaced_character_starts_with_the_spawn_kit` (0.41 s) -> `keys::a_full_table_gives_a_new_player_the_place_of_one_who_came_and_went_but_not_of_one_who_stayed` (`2.39 s` -> `2.16 s`).
  - `interest::a_chunk_let_go_is_followed_no_longer` (0.39 s) -> `interest::a_view_distance_walked_in_a_straight_line_stays_within_its_session_and_allocates_nothing` (`3.73 s` -> `2.91 s`).
  - Broken-version checks: omitting `self.wielded[id] = 0` in `server/src/characters.rs#Kits::reset` failed `keys::a_full_table_...` (`a replaced character starts with the spawn kit's first slot: left: 1, right: 3`); dropping `Received::Late` in `server/src/pilot.rs` failed `walk::a_player_stands_...` (`the server did not count the late input`); skipping `characters.keep` on supersede in `server/src/sim.rs#Sim::take_asks` failed `keys::a_player_who_comes_back_...`.
- Fold 7 (`scenarios/inputs.rs`, `scenarios/handshake.rs`, `scenarios/link.rs`, `scenarios/cache.rs`): folded 22 server-starting tests into sibling scenarios (`servers.txt` 72 -> 50; 51 after rebasing `world::predicted_walk::route` from `main`; ~5.5 s saved):
  - `inputs.rs`: folded all 7 `refused_as_a_breach` tests into `inputs_out_of_order_or_far_ahead_are_judged_one_by_one_and_the_session_goes_on` (`2.57 s` -> `1.59 s`; ~1.0 s saved).
  - `handshake.rs` + `cache::a_seeded_client_joins_a_server_of_its_own_content_without_a_fetch`: folded 5 tests onto the `skewed` + `right` server pair in `a_client_that_declines_a_server_may_join_another_and_the_declined_server_counts_the_reason` (`3.39 s` -> `0.81 s` across `handshake`; ~2.4 s saved).
  - `link.rs`: folded `a_client_that_quits_while_connected_still_says_goodbye` into `a_client_joins_hears_the_ticks_and_leaves_cleanly` (1 server removed).
  - `cache.rs`: folded 9 `start_server_of(OTHER, ...)` tests onto the shared `OTHER` server in `a_client_fetches_a_server_s_content_once_and_a_client_of_the_same_cache_fetches_nothing` (`4.54 s` -> `2.43 s` across `cache`; ~2.1 s saved).
  - Broken-version check: changing `SessionEnd::Lost` close code in `core/src/net/server.rs` from `CloseCode::Violation` to `CloseCode::Done` failed both `inputs::inputs_out_of_order_...` (`the hostile client was not told it broke the protocol: left: Some(Done), right: Some(Violation)`) and `cache::a_client_fetches_...` (`left: Some(Done), right: Some(Violation)`).
- Merged at 737632c2 after carbon's verify (merge; its two comment Nits fixed in 05790860). Counted suite run of 05790860 on the reference machine: 107 s of 151 (other CPU 2.7 %), against 147 s on main, so 44 s of headroom. A first measured run of the same commit exited 4 four seconds into the rust tests with no test named; the repeat passed. On the merged result: check 17 s, suite 84 s and 85 s unmeasured, and one run with one unnamed failed test.

## Harvest
- [x] perf (to the closing commit; learning L-BYCWSZLDV5GKW3NJ): no runtime performance surface changed; test-suite cycle headroom recovered by folding 47 redundant server-starting tests (`server/tests/servers.txt` 97 -> 50 before `main`'s +1, ~40 test-seconds saved on the build host), reusing the `world::crowd` crowd for `hunt` before `walk`, running `world::viewer` first in `.config/nextest.toml` (`priority = 25`), using `short-view-distance` in `scripts/window-ui.sh`, and closing `scripts/window-smoke.sh` once its two post-session viewpoints are shot (unmeasured build-host suite 107–120 s -> 79 s).
- [x] note (backlog B-MS3OGKLE4HZWIDSJ): `scenarios::keys::a_full_table_gives_a_new_player_the_place_of_one_who_came_and_went_but_not_of_one_who_stayed` failed once on an unchanged rejoin line right after `stranger.join` returned `Declined` (`ServerFull`), passing 5/5 on rerun; `server/src/session.rs#serve_session` drops `in_flight` and calls `session.end` after `lane.leave` / `session.decline`, matching the same connection-teardown race as `core/src/net/client.rs#join` returning `Decline::ServerFull` on `CONNECTION_REFUSED`.
- [x] note (backlog B-OTCHUS6JUEIIBV3F): `scenarios::walk::a_player_predicted_over_an_impaired_link_walks_to_the_wall_and_settles_where_the_server_says` failed once on unchanged `lose_each_stream_of_the_tick` (`rtt-100: shown 0 m from a word that did not come`), passing on rerun.

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 folded `night::a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit` into `capi/tests/c_api.rs` (servers.txt 97 -> 96)
- 2026-12-14 folded 6 redundant `night.rs` sky/hand tests into `every_client_sees_the_glowstick_wielded_and_night_hunt` (servers.txt 96 -> 90)
- 2026-12-14 folded 2 redundant `doll.rs` tests into `a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch` (servers.txt 90 -> 88)
- 2026-12-14 folded `allocation::a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads` into `steady_ticks_allocate_nothing_on_the_sim_and_generation_threads` (servers.txt 88 -> 87)
- 2026-12-14 folded 7 redundant `world.rs` / `terrain.rs` server tests into sibling `world.rs` scenarios (servers.txt 87 -> 80)
- 2026-12-14 folded 8 redundant `walk.rs`, `keys.rs`, `night.rs`, and `interest.rs` tests into sibling scenarios (servers.txt 80 -> 72)
- 2026-12-14 folded 22 redundant `inputs.rs`, `handshake.rs`, `link.rs`, and `cache.rs` tests into sibling scenarios (servers.txt 72 -> 50)
- 2026-12-14 overlapped `night.rs` walkway positioning with dusk fall (-2.5 s) and kept lossy `dig` standalone (-5.4 s vs folded lossy churn)
- 2026-12-14 recorded back-to-back suite comparison, `mise run check`, and `dp check` evidence in `STATE.md`
- 2026-12-14 rebased onto `main` (`29aa2e66`, servers.txt 51), fixed all 3 Musts (with break-then-pass and 10/10 under-load proofs), 3 Shoulds, and 3 Nits, and cut critical-path time in `window-ui.sh`, `window-smoke.sh`, `world::crowd`, and `.config/nextest.toml` (unmeasured suite 79 s, check 21 s)
- 2026-12-14 phase execute → finalize
