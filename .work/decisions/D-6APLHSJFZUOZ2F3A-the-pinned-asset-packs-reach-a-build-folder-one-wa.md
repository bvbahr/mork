---
status: accepted
importance: structural
date: 2026-12-09
read_if:
  - you make a build tool put a folder in place
  - you add a build, deploy or run step that needs the unpacked asset packs
  - you change how mork-assets unpacks
refs:
  - tools/support/src/placing.rs
  - scripts/env.sh
  - tools/assets/src/unpack.rs#unpack
  - core/src/actors/stamp.rs#Stamp
  - client/src/actors_scene.c#actors_scene_assets
---

# D-6APLHSJFZUOZ2F3A The pinned asset packs reach a build folder one way, assets_unpack; a run that must not unpack refuses with assets_needed

## Context
The pinned asset packs reached a build folder in several ways: some steps unpacked them, others refused with remedies of their own, and two unpacks into one folder built the same half-made folder and could delete each other's.

## Decision
- The pinned asset packs reach a build folder one way: env.sh's assets_unpack (mork-assets unpack), called by every build or deploy step that needs them (bundle.sh, fixtures.sh, test.sh's unpack step, the build and assets mise tasks). It skips a folder unpacked from the current pin.
- mork-assets unpack holds an exclusive lock on <dir>.lock from its check to its rename, so a second unpack waits, then finds the folder made. It does so through mork_tool_support::placing, the build tools' one way of putting a folder in place, which names the lock and the half-made folder by the folder's whole name (<dir>.lock, <dir>.partial; never Path::with_extension, which replaces an extension) and removes a half-made folder its maker drops; mork-content holds <content_root>.lock across a run the same way.
- A run that must not unpack (a bundle's, which has no toolchain; a measured one, which builds nothing) refuses with assets_needed, naming one command, `mise run assets`.

## Why
A build that a deploy depends on makes its own input, by the same rule build.sh and mork-content follow, and one refusal with one remedy is one way of doing one thing. The lock sits beside the folder, apart from rob1.lock, so it works under a caller's shared hold of that.

## Consequences
- Each assets_unpack costs one cargo run start and a digest of the cached packs; it downloads only what the shared cache lacks. On a build folder with no cargo output the first call compiles mork-assets in dev, about 11 s after content.sh's dev build of mork-core, which a deploy already makes.
- The lock file stays after a crash, harmlessly; the kernel releases the lock, and the next unpack removes a leftover partial folder.
- The client's own "no unpacked assets" line stays product output, for a client with no asset folder, which joins and draws no actors (a bundled client has no mise): the client passes a null asset folder when it has no unpacked assets at the default folder, and a missing `--assets` folder fails its start (`client/src/actors_scene.c`, `actors_scene_assets`). A folder given but lacking a wanted pack fails the content load with `AssetPackMissing`, and the client declines the join with it (`mork_core_decline_join`); no asset pack is fetched, as asset packs come with the install (D-J6WNW7CWF5FMQ7CZ).
