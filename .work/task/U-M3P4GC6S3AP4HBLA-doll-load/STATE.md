---
phase: execute
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - slice/avatar PLAN.md task 1's done-when criteria 1-6 hold, each shown by its named test
  - CI green on the branch
---

# task/doll-load

## Purpose
The core loads the player doll from the pinned release, and every kind's model resolves through the pinned manifest; nothing drawn changes

## Scope
In: slice/avatar PLAN.md "Task 1: doll-load", its In list: B-PNP4AKH5PAA6JZVW widened to dolls (step 1, which may merge
alone); the manifest placed beside the packs and every kind resolved from it; `skelly.body` pinned; the doll reference
named; the rig reader, the eye, the motions reader and clip resolution behind a role map the caller hands in.
Out: PLAN.md's Out list; the role map's source (step 7's map, pending the owner's doll-clips answer).

## Context & constraints
- The lookup of a kind's model is the core's (`core/src/actors/manifest.rs#Manifest::resolve`), and the asset tool
  calls it at fetch: one way to find a model, read from the release's own manifest.
- Steps 1 to 6 do not wait on doll-clips; step 7's map source does (A: `figures.json`, B: a table in code).
- Tasks 1 and 2 merge together, so main never holds a loader nothing calls; step 1 merges alone.


## Next
Steps 1 to 3 committed; step 4 (name the doll reference), then the rig reader and the eye (steps 5 and 6).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 1 (B-PNP4AKH5PAA6JZVW): `AssetsContent` is the one type for `assets.json`, without `models`; the tool's own
  `AssetContent` is gone. Fetch resolves each kind's model in the manifest as a mob or a doll, pack included
  (`core/src/actors/manifest.rs` tests: found as a mob and as a doll; refused in neither list, an item, in both, in
  another pack than content names, in a pack the assets do not list). `mise run assets` passes on the base set
  locally; `cargo test -p mork-assets`, `-p mork-content`, `-p mork-core --lib manifest` and clippy pass.
- Steps 2 and 3: `mork-assets unpack` places the pinned manifest beside the packs, in the stamp
  (`tools/assets/src/unpack.rs` test: the placed copy has the pinned digest; another manifest unpacks again). The core
  resolves every kind's files from it (`Manifest::mob_files`, `doll_files`; `capi/src/actors.rs#kind_files`);
  `KindFiles::in_pack` is gone. `core/tests/manifest.rs`: the shipped kinds resolve to exactly the paths the old layout
  built; `skelly.body/player` resolves to its rig, five parts and three motions files, all present. A path leaving its
  pack is refused. The pin and `content/shared/assets.libsonnet` list `skelly.body` (digest a03bed24…, as GitHub's
  release lists it and the tool verified on download). c_api's actor content tests pass.
- Perf: the placed manifest is 4.55 MB and parses in about 50 ms (`core/tests/manifest.rs`, opt-level 2, this host),
  once per content load, on the client's first-frame path (budget 3 s, measured at task 2).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 step 1: one assets type; the release check resolves every kind's model as a mob or a doll
- 2026-12-08 steps 2-3: the manifest placed beside the packs and every kind resolved from it; skelly.body pinned
