---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - claude
created: 2026-12-09
success_criteria:
  - 'rig.rs''s two frames checks (`resolve_pose_clip`, `resolve_overlay`) are `at_least("frames", n, 1)`, refusing as `clip <name>: frames 0 is outside 1..`'
  - 'doll.rs''s rig bone bound is `within("bones", n, MAX_BONES)` behind the rig file''s path, refusing as `<rig path>: bones 65 is outside 1..=64`'
  - 'rigs.rs''s mob bone bound is `within("bones", n, MAX_BONES)` behind the kind''s name, so a mob of no bones is refused too, as `<name>: bones 65 is outside 1..=64`'
  - 'every other hit of `rg ''is_empty\(\)|== 0|u32::MAX|usize::MAX''` in core/src/actors and outside core/src/content is judged: moved onto the helpers where it bounds a loaded or supplied number with a reason, or named here with why it is not one'
  - 'tests: one test per moved check pins the exact refusal; the tests that read the old wording take the new; targeted local tests pass'
  - ci.yml's linux and windows jobs pass on task/loader-counts
  - the report shows each refusal before and after, and Harvest carries the D-P47MGYQK4IQPVQZO amendment as exact record text
---

# task/loader-counts

## Purpose
Move the actor loaders' hand-made count checks, and any other outside core/src/content, onto content's number helpers (between, within, at_least), so a count is refused one way and in one wording everywhere.

## Scope
In: rig.rs's frames checks, doll.rs's and rigs.rs's bone bounds, and any other hand-made count or "no upper end" check outside core/src/content that a sweep of `is_empty()|== 0|u32::MAX|usize::MAX` finds; their tests.
Out: what the loaders accept beyond the mob's new lower end; wire decoders and footprint arithmetic that refuse with no reason (an `Option` or a `MorkResult` code); runtime guards that judge no loaded value.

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
CI is green on run 48276196395. The lead reviews, harvests and finalizes.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- criterion 1: rig.rs `resolve_pose_clip` and `resolve_overlay` call `at_least("frames", .., 1)` and map the reason to `LoadError("clip {name}: {why}")`, the prefix the clip's other refusals carry. Before: `clip {name} has no frames`; after: `clip {name}: frames 0 is outside 1..`
- criterion 2: doll.rs `resolve_rig` calls `within("bones", rig.bones.len(), MAX_BONES).map_err(|why| at(path, why))`. Before: `<rig>: 65 bones, not 1 to 64`; after: `<rig>: bones 65 is outside 1..=64`
- criterion 3: rigs.rs `load_mob` calls `within("bones", ..)` behind `{name}: `, right after the body is read and before the mesh is (the count is the body's, and a test then needs no 65-joint GLB). Before: `<name>: 65 bones, more than 64`, and 0 bones passed this check; after: `<name>: bones 65 is outside 1..=64`, 0 refused as `bones 0 is outside 1..=64`
- criterion 4, moved besides the three: core/src/world/block.rs `MorkBlockTable::validate`, a content value's own check living in world: `{n} kinds of block are outside 1..=64` becomes `within("kinds", kinds, MORK_BLOCK_KINDS)`, `kinds 0 is outside 1..=64`; `MorkBlock::validate`'s `emission {e} is past 15` becomes `between("emission", emission, 0, MAX_LIGHT)`, `emission 16 is outside 0..=15` (a number, which D-P47M gives the helpers). Kept, and why:
  - core/src/actors: arena.rs:67 (a zero-size layout), table.rs:381 (free slots at run time), layers.rs:75 (no corners to fit, a computation), pose.rs/math.rs/layers.rs `== 0.0` (arithmetic guards), rig.rs:278/290 (path text), glb.rs:460-461 (tests feeding usize::MAX to the reader): none judges a count read from a file
  - capi/src/actors.rs:152/192 `spec.actors == 0`: 0 is a valid spec (no table), a branch, not a refusal; its upper bound refuses as `MorkResult::BadArgument` with no reason to word
  - core/src/session.rs `MorkSessionSpec::slots` and core/src/protocol.rs's and announcement.rs's `count <= MAX_*`: footprint arithmetic and wire decoding that answer `None`/false with no reason (D-P47M: the session block's size check is outside the rule)
  - core/src/pages.rs, session.rs, replica.rs, settings.rs `u32::MAX`: sentinels (NOT_LIVE, NO_PAGE, NO_SLOT, NO_ENTRY, MIXED), not bounds; coords.rs:116, sim.rs:80, block.rs:97, worldgen.rs:102 `unwrap_or(MAX)`: saturating conversions, the value then bounded by a helper or used as a count
  - core/src/metrics.rs, remotes.rs, fifo.rs, stack.rs, table.rs, workers.rs, sky.rs, thread_cpu.rs, sim.rs, residency.rs, replica.rs `== 0` / `is_empty()`: run-time state (empty queues, counters), no loaded value
  - tools/ and build.rs `is_empty()`: a name's or an env var's text, a bare value's own wording (D-P47M), not a count
  - server/tests/world.rs:1131: a trial's `assert!` on MORK_TRIAL_PLAYERS, a test precondition that panics, not a refusal a loader returns
- criterion 5: rig.rs `a_clip_of_no_frames_is_refused_as_a_count` pins both clips' refusal; block.rs `a_palette_counts_its_kinds_from_one_to_what_the_code_holds` pins kinds 0 and 65, `a_block_that_cannot_be_is_named_by_its_id` pins `block 1: emission 16 is outside 0..=15`; core/tests/doll.rs `a_rig_of_more_bones_than_a_pose_holds_is_refused` and core/tests/actor_table.rs `a_mob_of_more_bones_than_a_pose_holds_is_refused` pin the bones refusals with their prefixes; server.rs `options_the_content_s_own_checks_refuse_start_nothing` pins `kinds 0 is outside 1..=64`. Local: `cargo test -p mork-core --lib -- actors::rig::tests world::block::tests` 4 passed; `cargo fmt --check` clean. The doll, actor_table and server tests need the compiled content, the unpacked assets and the fixtures, which this host's build folder lacks: CI runs them
- criterion 6: ci.yml run 48276196395 on c4fcf7b9, linux and windows jobs green

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: amend D-P47MGYQK4IQPVQZO's loader bullet to read: "Loaders outside content keep their own error type under the same names (`Doll::validate_eye_height` returns `LoadError`) and judge numbers through the same helpers, `between`, `within` and `at_least`, mapping the reason into their error behind the clip's or file's prefix (`clip <name>: frames 0 is outside 1..`, `<rig path>: bones 65 is outside 1..=64`). A content value whose check lives outside core/src/content (`MorkBlockTable::validate`, `MorkBlock::validate`) uses them too." Add refs core/src/actors/rig.rs#resolve_pose_clip, core/src/actors/doll.rs#resolve_rig, core/src/actors/rigs.rs#load_mob, core/src/world/block.rs#validate
- [ ] perf: no measurement owed: each moved check is the same one comparison as before, run once per clip, rig or palette at load, off every frame and tick path

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
