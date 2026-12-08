---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - The join's refusal is 'declined' everywhere (wire, connection state, stats, C API, UI stage, content file and its types; JoinRefusal, content/local/refusals.libsonnet (compiled refusals.json), UI_STAGE_REFUSED follow); 'refusal' is a want the server will not answer; build::Denied stays; capi::Refusal (a C API call that did not succeed) takes a name that is neither
  - 'The player''s key folder is ''player'': --player, player_dir, NoPlayerKey and their kin; ''identity'' keeps only content and build identity'
  - '''view'' stays for the C API''s borrowed snapshot and the UI''s view model; the named camera ones are viewpoints; the pump''s *_looks become *_checks; view.json keeps its name; the chunk volume is the view distance (view_horizontal_m and kin)'
  - 'The calls of sheets 2 and 3 (D-WBK5FRXWG7ZVCJJW): ''base'' for the base content set everywhere, no ''shipped'' or ''the product''; ''content pack'' and ''asset pack'' always qualified, the join text saying which differs; the sim''s hold is the sim''s reach; the server''s view, sim and interest extents one nested extent type, as the client''s view distance'
  - The memory block has one name, the process block (not core block or the client's block); the voxel's block keeps its name
  - The client's held volume is the held volume, not a window (replica and its docs)
  - 'bool no longer crosses the C API: trusted in mork_core_trust and opaque in MorkBlockTable are u8, checked like every other input; MORK_API_VERSION bumps'
  - PILLARS uses the new words, and the lead updates records from the list; CI green
---

# task/naming-calls

## Purpose
Apply the owner's naming calls of 2026-12-08 (drive-calls/2026-12-08-overarching.ask.json; the review's part 3, N1-N4, N9) across code, comments, docs, content and records, one term for one thing. Starts once slice/fit and slice/content are on main (both rename and move much of the same code).

## Scope
In: the seven calls as the lead gave them (declined join, player folder, the words for view, process block, held volume, no bool across the C API, prose follows): code, comments, docs, content, scripts, test names, PILLARS.md. One commit per call. Then the owner's calls of the overarching-2 and -3 sheets (D-WBK5FRXWG7ZVCJJW): base-name, pack-words, server-extents, sim-hold-word and look-word/look-more, one commit each.
Out: records (decisions, learnings, backlog, other units), which the lead edits on main from the list in the report; renames the calls do not cover (`build::Denied`).
Kept, one rule for the verb (the lead, 2026-12-08): "refuse" stays only for rejecting malformed or out-of-bounds input (`refused_seq`, `inputs_refused`), for the server's answer to a want (`protocol::Refusal`, `wants_refused`), and for trust refused (`MorkTrustVerdict::Refused`, the player's act or a changed key). A C API call that does not succeed returns an error; a table that fills is full and rejects; an allocation fails; the join is declined; a build is denied.

## Context & constraints
A pure rename keeps the wire; `PROTOCOL_VERSION` moves only if a message's bytes change. `MORK_API_VERSION` goes from main's 17 to 18 once, for all the calls. Validation on GitHub Actions; locally only targeted check, clippy, tests and the C lint.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
The owner's calls of sheets 2 and 3, recorded in D-WBK5FRXWG7ZVCJJW, for the naming coder, one commit each on a fresh branch from main:
1. base-name: "base" for the base content set everywhere; "shipped" and "the product" go (the set helpers `shipped()`, `shipped_pump`, `shipped_blocks`, `shipped_world` in core/src/content/mod.rs and their callers, capi/src/settings.rs's `shipped`, client/src/ui_test_main.c's `shipped`, `shipped=$(content_dir base)` in scripts/client-test.sh, test names such as `the_shipped_set_loads`, and the comments of content/sets/*.jsonnet and content/packs/mork.{deadvox,test}.libsonnet). Keep "shipped" where it means something else (a skelly release's files, a bundle, a build).
2. pack-words: "content pack" and "asset pack", always qualified; declines.libsonnet's `structural_content` text says the asset packs differ, and its checks in scripts/client-test.sh and scripts/window-ui.sh follow; the asset pack names in code (`MORK_MAX_PACKS`, `MORK_PACK_NAME_BYTES`, `MorkAnnouncement::packs`/`pack_count`, `AssetsContent::packs`, `KindModel::pack`, client/src/visit.c's log line).
3. server-extents: one nested extent type for view, sim and interest in ServerWorldContent and content/local/server.libsonnet (B-TGJ3WLXDKC3CF33B), with B-AIOMJ7QD6BYJOW3U's bound if it fits.
4. sim-hold-word: the sim's hold is the sim's reach in comments (server/src/residency.rs, server/src/sim.rs, core/src/world/{coords,table}.rs, server/tests/world.rs); a hold stays the stalled step.
5. look: the pump's `*_looks` become `*_checks` (`view_distance_looks`, `held_looks`, `mesh_looks` in core/src/content/client.rs and content/local/client.libsonnet, `held_looks_left` in core/src/replica.rs); view.json keeps its name.
`MORK_API_VERSION` moves once if the header changes. The records follow on main from the coder's report.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Call 1, the join is declined: `JoinRefusal` is `protocol::Decline` (beside the want's `Refusal`), `MorkRefusal` is `MorkDecline`, the view's `refusal` is `decline`, `refusals.json` is `declines.json` (`DeclineContent`), `UI_STAGE_DECLINED` with the stage name "declined", Luau `Decline`; the client logs `declined:`; the server's `Gate::refuse` is `Gate::decline`. `capi::state::Refusal` is `CallError`, and the C API's non-Ok result is "an error" in its `must_use` texts, PILLARS, `header.sh` and `lint-c.sh`. `MORK_API_VERSION` 18. Wire unchanged. Local: `mise run check` passes; core and capi decline, start failure, protocol and settings tests pass.

- Call 2, the key folder is the player's: `MorkConfig::player_dir`, the client's `--player` (and `default_player_dir`), `MorkResult::NoPlayerKey`, `state::player_key`; the scripts pass `--player`. The server's own key, also called identity, is `key` (`server_key` in its main, `Server::start(options, key)`), and the scenarios of keys and trust are `server/tests/scenarios/keys.rs`. Local: `mise run check` passes; the c_api init tests pass.
- Call 3, the words for view, without the look: the camera's named views are viewpoints (`camera.viewpoints` in view.json, `ViewpointContent`, `MorkViewpoint`, `MORK_MAX_VIEWPOINTS`, `MORK_VIEWPOINT_NAME_BYTES`, `MorkViewSettings::viewpoints`, the client's `--viewpoint-shots` and its `shot: viewpoint` line). The chunk volume is the view distance: `MorkViewShape` is `MorkViewDistance`, client.json's `world.view` is `world.view_distance` (`ViewDistanceContent`), server.json's `view_horizontal_m`/`view_vertical_m` are `view_distance_horizontal_m`/`view_distance_vertical_m`, `MorkSettings::visit_view_distance`, the stats `view_distance_chunks`/`_resident`/`_meshed`, the pump limits `view_distance_changes`/`view_distance_looks` (`MAX_VIEW_DISTANCE_CHANGES_PER_PUMP`), the replica's `ViewDistanceFrom`, and the content set `short-view-distance`. `MAX_VIEW_METRES`, which also bounds the sim, interest and spawn height, is `MAX_DISTANCE_METRES`. A kind's model is its model, not its look (`ActorsContent::feed_structural`, tools/content/tests/identity.rs). The look (view.json and its types) is held for the owner. Wire unchanged. Local: `mise run check` passes; core, capi and content tests on content, the replica and settings pass, but for two c_api tests that want unpacked assets; mork-server lib tests pass.
- Call 1, more (the lead, from the overarching review): a start the core gave an error for is `StartFailure::ConfigError` (`MorkStartFailure_ConfigError`, start_failures.json's `config_error`, the UI's "config-error"), and the client's stderr says "the core gave an error for …" where it said "the core refused …" (`erred` in actors_scene.c, `core_erred` in window_main.c). The GPU still refuses. Within the same `MORK_API_VERSION` 18. Local: `mise run check` passes; start failure, settings and decline tests pass.
- Call 4, the process block: the block the core is initialised in is the process block wherever it was the core's or the client's block (`state.rs`, `ffi.rs` init, `timings.rs`, `ring.rs`, the start failure `NoMemory` and its stderr line; `process_block` in c_api.rs). Where "the client's block" meant another block it says which: the session block (`session.rs`), the content and session blocks (`capi/src/actors.rs`); `MorkFootprint` is what the core needs of any block the client lends it. Local: `mise run check` passes.
- Call 5, the held volume: what the client holds of the world is its held volume, not a window (the replica's module doc, `look_from`, the pump limits' docs, `MorkResult::NoRoom`, `MorkSettings::session`, the replica's `expect`s and test names; `held_volume()` in the world and terrain scenarios, `held` in the allocation test). Where the replica's "window" was the box around the chunk looked from, it is the view distance (`ViewDistanceFrom`, interest.rs's `VIEW_DISTANCE_CHUNKS`). The sim's hold around a player (server/src/sim.rs, residency.rs) and the input lead, stream and pacing windows keep "window". Local: `mise run check` passes; the replica tests pass.
- Call 6, no `bool` across the C API: `mork_core_trust` takes `trusted` as a `u8`, 1 or 0, and refuses anything else with `BadArgument` (the question stays open); `MorkBlock::opaque` and `solid` are `u8`, and `MorkBlockTable::fault` refuses a flag past 1, so init and the footprint refuse such a config. The flags the core writes are `u8` too, so that no `bool` crosses either way: `MorkAim::hits`/`places`, `MorkPlayer::grounded`. The ffi rules say so. No further API bump (18 already). Tests: `trust(2)` and a block flag of 2 in c_api.rs. Local: `mise run check` passes; the touched capi, core and content tests pass.
- Call 7, prose follows: PILLARS says a flag crosses the C API as a byte, never a `bool`, and that the core lends views into the blocks the client lent it; identity.rs says a build id is never a reason to decline. A sweep of comments, docs, content and scripts for the old words of calls 1 to 6 finds none left but the judgement sites in the report. Records are listed for the lead, not edited.
- CI 47972958805 at d77e12f (calls 1 to 7): green (linux and windows); `check took 18 s of its 60 s budget`, `the suite took 123 s of the 120 s it is held to on rob1`, `the suite but its drawn steps took 82 s of its 105 s budget`; the runner's governor is flagged (L-B4FDU6J4UGHQGRBS), so its timings do not compare with the budgets.
- Review fixes (Fable at 3363673, the lead's calls), after merging origin/main (records sweep 2; ui-screen.sh keeps "declines" with main's decision id): `mork_core_send_input`'s `jump` and `mork_core_actor_set_locomotion`'s `chasing` (was a `u32`) are `u8`, 1 or 0, else `BadArgument`, through one `flag` in ffi.rs that `trust` uses too; tests `send_jumping(2, …)`, locomotion with chasing 2, and the footprint with `opaque` or `solid` 2. `scripts/header.sh` fails a header with any `bool` outside comments. The C API docs and test names say "an error" where a call does not succeed (ffi.rs, state.rs, actors.rs, c_api.rs); visit.c says "the core gave an error for the connect"; `erred`/`core_erred` are `core_failed`; full tables reject, allocations fail (ui_pool), worldgen's skew is declined; `fn refusal` in server.rs is `start_error`. The process block where a line wrapped (ffi.rs, fifo.rs), the session block in session.rs. The view leftovers (sky.rs, sim.rs, habitus.rs, walk.c) and the sim's hold (residency.rs, sim.rs). `view_distance_changes` is `held_changes` (`MAX_HELD_CHANGES_PER_PUMP`, client.json's `pump.held_changes`); the replica's `ViewDistanceFrom` is `Within` (the chunks within the view distance around the held volume's centre), `view_distance_moves` is `recentrings`. `MAX_DISTANCE_METRES` is `coords::WORLD_HEIGHT_METRES`, derived from `MIN_Y`/`MAX_Y`. `from_join` is `from_decline`. Local: `mise run check` passes; header.sh passes; capi tests pass but the two that want unpacked assets; core replica/content/block tests, mork-server lib and mork-content pass.
- CI 47976275533 at 4e71cd0 (the review fixes on the merge of main): green (linux and windows); `check took 20 s of its 60 s budget`, `the suite took 139 s of the 120 s it is held to on rob1`, `the suite but its drawn steps took 91 s of its 105 s budget`; the runner's governor is flagged (L-B4FDU6J4UGHQGRBS), so its timings do not compare with the budgets.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: none: the calls rename and recheck; no code path does more work.
- [x] decision: no `bool` crosses the C API either way; a flag is a `u8`, 0 or 1, refused otherwise when it comes in (the owner's call of 2026-12-08; amends D-4SQBHPR4NLSROU5T) → D-4SQBHPR4NLSROU5T edited in place
- [x] decision: one word for one thing: the owner's calls, the words each keeps, and the verb rule (refuse, reject, decline, deny, fail, an error), so they outlast this task (overarching review 3, R3-A1); the look is added to it when the owner calls it → D-WBK5FRXWG7ZVCJJW
- [x] backlog: "interest volume" in D-DN5S2O3ILYK6OQWP, D-BRJGP6EVDI7UABQI, D-JVZKFAZKHJMQBQBJ and D-PSG42SGCEEZ762OS names the client's view distance or held volume and the sim's radius alike; one word each, an owner call → B-J2UKKBPN2QHK5ZDR, called (the sim's reach) and applied to the records on main, then dropped
- [x] backlog: the "near view" (the part of the view distance meshed voxel by voxel) and the bench mark `connect-to-near-view` keep "view"; rename with a break in the mark's series, or keep, an owner call → B-3VBG523NB37VQMDO (needs: owner)

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 records sweep 2: criteria name the content sources, content/local/*.libsonnet
- 2026-12-08 records follow the calls on main: decisions, learnings, backlog and open units' docs; D-4SQBHPR4NLSROU5T carries the no-bool rule; harvest backlog B-J2UKKBPN2QHK5ZDR, B-3VBG523NB37VQMDO (needs: owner)
- 2026-12-08 overarching review 3: the calls and the verb rule recorded as D-WBK5FRXWG7ZVCJJW; CI evidence names the jobs linux and windows (R3-A1, R3-D1)
- 2026-12-08 the owner's calls of sheets 2 and 3 (base, qualified packs, nested server extents, the sim's reach, the pump's checks; view.json keeps its name) recorded in D-WBK5FRXWG7ZVCJJW; criteria and Next take them as the coder's next work
- 2026-12-08 base-name: "base" for the base set in code, tests, scripts and content comments; "shipped" stays for builds, bundles and a skelly release's files (branch task/naming-calls-2, as task/naming-calls is held by a stale worktree)
- 2026-12-08 pack-words: "content pack" and "asset pack" always qualified: MORK_MAX_ASSET_PACKS, MORK_ASSET_PACK_NAME_BYTES, MorkAnnouncement::asset_packs/asset_pack_count, AssetsContent::asset_packs (assets.json and the pin's asset_packs), KindModel::asset_pack, the manifest entries' asset_pack (skelly's `pack`); the structural decline says the asset packs differ; MORK_API_VERSION 19
- 2026-12-08 server-extents: server.json's view_distance, sim_reach and interest are each an ExtentContent { horizontal_m, vertical_m } (core/src/content/reach.rs), whose check holds the bound in one place for them and the client's view distance; the rest of B-AIOMJ7QD6BYJOW3U (one owner of the box rule, the bound's own reason) is left to it
- 2026-12-08 sim-reach: the box of chunks the sim keeps around a player is the sim's reach in every comment (residency, sim, coords, table, the world tests); hold stays the verb and the step that waits
