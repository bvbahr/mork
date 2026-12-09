---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - claude
created: 2026-12-09
success_criteria:
  - 'rig.rs''s two frames checks (`resolve_pose_clip`, `resolve_overlay`) are `at_least("frames", n, 1)`, refusing as `clip <name>: frames 0 is outside 1..`'
  - 'doll.rs''s rig bone bound is `within("bones", n, MAX_BONES)` behind the rig file''s path, refusing as `<rig path>: bones 65 is outside 1..=64`'
  - 'rigs.rs''s mob bone bound is `within("bones", n, MAX_BONES)` behind the kind''s name, as `<name>: bones 65 is outside 1..=64`'
  - 'every other hit of `rg ''is_empty\(\)|== 0|u32::MAX|usize::MAX''` in core/src/actors and outside core/src/content is judged: moved onto the helpers where it bounds a loaded or supplied number with a reason, or named here with why it is not one'
  - 'tests: one test per moved check pins the exact refusal; the tests that read the old wording take the new; targeted local tests pass'
  - '`Server::start` prefixes the palette''s and the worldgen''s refusals with `blocks: ` and `worldgen: `, as `MorkConfig::validate` does, and its test pins both'
  - '`ServerContent::validate`''s spawn-column bound is `between`, and `positive` is judged against the helpers'
  - ci.yml's linux and windows jobs pass on task/loader-counts with origin/main merged in
  - the report shows each refusal before and after, and Harvest carries the D-P47MGYQK4IQPVQZO amendment as exact record text
---

# task/loader-counts

## Purpose
Move the actor loaders' hand-made count checks, and any other outside core/src/content, onto content's number helpers (between, within, at_least), so a count is refused one way and in one wording everywhere.

## Scope
In: rig.rs's frames checks, doll.rs's and rigs.rs's bone bounds, and any other hand-made count or "no upper end" check outside core/src/content that a sweep of `is_empty()|== 0|u32::MAX|usize::MAX` finds, and the number checks of a content value's validate that lives outside core/src/content (`core/src/world/block.rs`); the server's prefixes on those refusals (the review's M1); content's one hand-worded bound left, the spawn columns in core/src/content/server.rs; their tests.
Out: what the loaders and content accept; wire decoders and footprint arithmetic that refuse with no reason (an `Option` or a `MorkResult` code); runtime guards that judge no loaded value.

## Context & constraints
D-P47MGYQK4IQPVQZO (amended by task/count-least) gives numbers `between`, `within` (from 1) and `at_least` (no upper end), in core/src/content/mod.rs. Loaders outside content keep their own error type (`LoadError`) and add the clip or file prefix to the helper's reason, as `read_clips` does for the role map.

### Origin
Promoted from backlog: B-M7PGMWDHOTERB7YD The actor loaders count frames and bones through content's helpers

### Why
One way per thing: content checks every count through between, within or at_least (D-P47MGYQK4IQPVQZO), but the actor loaders check their own: rig.rs's two "has no frames" checks, doll.rs's bone bounds by hand, and rigs.rs's bone bound worded otherwise and with no lower end. task/count-least's scope was core/src/content only.

### Notes
- rig.rs's frames checks become at_least("frames", n, 1); doll.rs's and rigs.rs's bone bounds become within("bones", n, MAX_BONES). Each maps the reason into its LoadError with the clip or file prefix, and the tests take the new wording. Amend D-P47M's loader bullet to say loaders outside content use the same number helpers as well as the same names.
- From overarching review 20.
- B-M7PG was on the lead's local main (a7b3c678, the overarching review's commit) and not yet on origin/main, so the branch starts there: `dev-proc new --from` needs the item.


## Next
CI is green on run 48278661924 with the review applied and origin/main merged. The lead harvests and finalizes.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- criterion 1: rig.rs `resolve_pose_clip` and `resolve_overlay` call `at_least("frames", .., 1)` and map the reason to `LoadError("clip {name}: {why}")`, the prefix the clip's other refusals carry. Before: `clip {name} has no frames`; after: `clip {name}: frames 0 is outside 1..`
- criterion 2: doll.rs `resolve_rig` calls `within("bones", rig.bones.len(), MAX_BONES).map_err(|why| at(path, why))`. Before: `<rig>: 65 bones, not 1 to 64`; after: `<rig>: bones 65 is outside 1..=64`
- criterion 3: rigs.rs `load_mob` calls `within("bones", ..)` behind `{name}: `, right after the body is read and before the mesh is (the count is the body's, and a test then needs no 65-joint GLB). Before: `<name>: 65 bones, more than 64`; after: `<name>: bones 65 is outside 1..=64`. A body of no bones is refused before this check, as it was, for having no head bone (`resolve_body`), so the lower end is unreachable for a mob and is stated for the one shape
- criterion 4, moved besides the three: core/src/world/block.rs `MorkBlockTable::validate`, a content value's own check living in world: `{n} kinds of block are outside 1..=64` becomes `within("kinds", kinds, MORK_BLOCK_KINDS)`, `kinds 0 is outside 1..=64`; `MorkBlock::validate`'s `emission {e} is past 15` becomes `between("emission", emission, 0, MAX_LIGHT)`, `emission 16 is outside 0..=15` (a number, which D-P47M gives the helpers). Kept, and why:
  - core/src/actors: arena.rs:67 (a zero-size layout), table.rs:381 (free slots at run time), layers.rs:75 (no corners to fit, a computation), pose.rs/math.rs/layers.rs `== 0.0` (arithmetic guards), rig.rs:278/290 (path text), glb.rs:460-461 (tests feeding usize::MAX to the reader): none judges a count read from a file
  - capi/src/actors.rs:152/192 `spec.actors == 0`: 0 is a valid spec (no table), a branch, not a refusal; its upper bound refuses as `MorkResult::BadArgument` with no reason to word
  - core/src/session.rs `MorkSessionSpec::slots` and core/src/protocol.rs's and announcement.rs's `count <= MAX_*`: footprint arithmetic and wire decoding that answer `None`/false with no reason (D-P47M: the session block's size check is outside the rule)
  - core/src/pages.rs, core/src/session.rs, core/src/replica.rs:58, capi/src/settings.rs `u32::MAX`: sentinels (NOT_LIVE, NO_PAGE, NO_SLOT, NO_ENTRY, MORK_ACTOR_KIND_MIXED), not bounds; so are core/src/world/light.rs:299 (an unreached distance) and core/src/replica.rs:445 (no coarse level); core/src/world/coords.rs:116, server/src/sim.rs:80, core/src/world/block.rs:97, core/src/world/worldgen.rs:102 `unwrap_or(MAX)`: saturating conversions, the value then bounded by a helper or used as a count
  - core/src/{metrics,fifo,stack,workers,thread_cpu,replica}.rs, core/src/world/{table,sky}.rs, capi/src/remotes.rs, capi/src/state.rs:932, server/src/{sim,residency}.rs `== 0` / `is_empty()`: run-time state (empty queues, counters, the first tick), no loaded value
  - capi/src/ffi.rs:235 (a caller's null or empty out-buffer), core/src/net/trust.rs:253/441 (a folder's and a line's text): no count
  - tools/ and build.rs `is_empty()`: a name's or an env var's text, a bare value's own wording (D-P47M), not a count
  - server/tests/world.rs:1131: a trial's `assert!` on MORK_TRIAL_PLAYERS, a test precondition that panics, not a refusal a loader returns
- criterion 5: rig.rs `a_clip_of_no_frames_is_refused_as_a_count` pins both clips' refusal; block.rs `a_palette_counts_its_kinds_from_one_to_what_the_code_holds` pins kinds 0 and 65, `a_block_that_cannot_be_is_named_by_its_id` pins `block 1: emission 16 is outside 0..=15`; core/tests/doll.rs `a_rig_of_more_bones_than_a_pose_holds_is_refused` and core/tests/actor_table.rs `a_mob_of_more_bones_than_a_pose_holds_is_refused` pin the bones refusals with their prefixes; server/src/server.rs `options_the_content_s_own_checks_refuse_start_nothing` pins `blocks: kinds 0 is outside 1..=64` and `worldgen: wall_kinds 0 is outside 1..=4`; content/server.rs `every_seats_spawn_column_is_within_the_span_of_the_world` pins the spawn refusal. Local: `cargo test -p mork-core --lib -- content::server world::block actors::rig` 12 passed, the 13th (`the_base_view_distance_is_followed_whole`) reading base content this host has not compiled; `cargo fmt --check` clean. The doll, actor_table and server tests need the compiled content, the unpacked assets and the fixtures, which this host's build folder lacks: CI runs them
- criterion 6 (the review's M1): `Server::start` maps the palette's refusal to `blocks: {why}` and the worldgen's to `worldgen: {why}`, as capi's `MorkConfig::validate` does; the habitus table's stays bare, its message naming its entry (`actor kind <key>: …`) as at its other callers. Before (on this branch): `kinds 0 is outside 1..=64`, and on main `0 kinds of block are outside 1..=64`; after: `blocks: kinds 0 is outside 1..=64`. Worldgen before: `wall_kinds 0 is outside 1..=4`; after: `worldgen: wall_kinds 0 is outside 1..=4`
- criterion 7: core/src/content/server.rs `ServerContent::validate`'s spawn columns go through `between(players.<name>, voxel, -MAX_SPAWN_VOXELS, MAX_SPAWN_VOXELS)`. Before: `players.spawn_x of the last seat 1048577 is past 1048576 voxels from the origin`; after: `players.spawn_x of the last seat 1048577 is outside -1048576..=1048576`. `positive` (rig.rs, used by rig.rs, rigs.rs and doll.rs) stays: it refuses 0 and the infinities, an open lower end and finiteness that none of the helpers states (`at_least(MIN_POSITIVE)` would pass +inf, and `between` up to `f64::MAX` names the type's maximum, which D-P47M forbids), and it returns the value it judged; the amendment below names it
- criterion 8: ci.yml run 48276196395 on c4fcf7b9, linux and windows jobs green, before the review; the run with origin/main merged in and the review applied is recorded below
- criterion 9: the before and after of each refusal is in criteria 1-3, 6 and 7 above; the D-P47M amendment is the decision line in Harvest
- criterion 8 (after the review): ci.yml run 48278661924 on 2f0d54a9, origin/main merged in (e03fec4b), linux and windows jobs green

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: amend D-P47MGYQK4IQPVQZO's loader bullet to read: "Loaders outside content keep their own error type under the same names (`Doll::validate_eye_height` returns `LoadError`) and judge counts through the same helpers, `within` and `at_least`, mapping the reason into their error behind the clip's, the file's or the kind's prefix (`clip <name>: frames 0 is outside 1..`, `<rig path>: bones 65 is outside 1..=64`, `<name>: bones 65 is outside 1..=64`). A value a pose divides by keeps the loaders' `positive`, which returns the value: it refuses 0 and the infinities, an open lower end and finiteness that no helper states. A content value whose check lives outside core/src/content (`MorkBlockTable::validate`, `MorkBlock::validate`, `MorkShape::validate`) uses the helpers too, and its caller adds the prefix (`MorkConfig::validate`, `Server::start`)." Add refs core/src/actors/rig.rs#resolve_pose_clip, core/src/actors/rig.rs#positive, core/src/actors/doll.rs#resolve_rig, core/src/actors/rigs.rs#load_mob, core/src/world/block.rs#MorkBlockTable, server/src/server.rs#start; add read_if "you add or change a count check in a loader outside content"
- [x] perf: no measurement owed: each moved check is the same one comparison as before, run once per clip, rig or palette at load, off every frame and tick path

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 harvested: D-P47M's loader bullet amended with refs and read_if. perf: none owed, load-time checks only
- 2026-12-09 phase execute → finalize
