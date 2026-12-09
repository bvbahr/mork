---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - agent (drive coder)
created: 2026-12-09
success_criteria:
  - The pinned asset packs are unpacked one way, env.sh's assets_unpack, which bundle.sh, fixtures.sh, test.sh and the build and assets mise tasks call; a run that must not unpack (frames.sh, ui-screen.sh) refuses with one wording, env.sh's assets_needed, naming one command, `mise run assets`; rg finds no other refusal or remedy for missing assets in scripts/, mise-tasks/ or the tests' support
  - On rob1, from a build folder with no unpacked assets, under `flock -s` of rob1.lock, a caller that used to refuse (fixtures.sh) unpacks them and goes on, and a run that refuses names `mise run assets`
  - '`mise run deploy unpack-once doll-close`, run bare from a build folder with no unpacked assets, passes'
  - Two unpacks into one folder at once leave it whole and unpacked once, as mork-assets unpack holds an exclusive lock beside the folder across its check and its unpack, and a unit test proves it
  - CI green at the tip; the suite gains no step
---

# task/unpack-once

## Purpose
A deploy, a build or a targeted test from a checkout whose build folder is new stops on missing unpacked assets and names the whole suite as the remedy, which is not run on the build host. A step that needs the assets makes them, one way, and a run that must not names one command.

## Scope
In: env.sh's assets_unpack and assets_needed; their use in bundle.sh, fixtures.sh, test.sh, ui-screen.sh, frames.sh (its refusal lines only) and the build and assets mise tasks; the test support's message; mork-assets unpack made safe to run twice at once.
Out: the client's own message when it finds no assets (a product's line, naming the tool a bundled client is unpacked with); frames.sh beyond its refusal (task/evidence-runs edits it); env.sh's wine runner lines (task/wine-quiet).

## Context & constraints
- The pinned packs are unpacked by `mork-assets unpack <compiled base set> <assets_dir>`, run from the checkout's top (it reads assets/skelly-release.json): it fetches what the pin names into the shared cache, then keeps a folder whose `.unpacked` stamp names this pin, else unpacks beside it and renames into place. Its input is the compiled base set (content.sh).
- The build folder is shared under `flock -s` of rob1.lock, so two callers in one checkout can unpack at once. Before this unit both made `<dir>.partial`, the same path, and could remove each other's half-made folder.

### Design: shape (a), with (b) kept for runs
Shape (a): one helper, env.sh's `assets_unpack`, which runs `mork-assets unpack` and so unpacks the pinned packs when they are missing or another pin's, and is a no-op otherwise. Every caller that is a build or deploy step calls it: bundle.sh (deploy's build), fixtures.sh (a prepare step), test.sh's own unpack step, the `build` mise task (whose runs, frame, shot and run, draw actors) and the `assets` mise task. A build that a deploy depends on makes its own inputs, and the stamp check makes the call cheap when nothing changed.

Shape (b) stays only for runs, as env.sh's `assets_needed <who>`: frames.sh's frames_shoot and ui-screen.sh. A run must not unpack: in a bundle, on the reference machine, there is no toolchain, and a measured run builds nothing inside its stamp. Its one remedy is `mise run assets`, which now fetches and unpacks. The tests' support (test-support/src/assets.rs) names the same command.

Safe to race: `mork-assets unpack` takes an exclusive lock (std's File::lock, flock on Linux) on `<dir>.lock` beside the folder across the stamp check and the unpack, so a second unpack waits and then finds the folder stamped; the half-made folder is still made beside and renamed into place, so a reader never sees half of one. The lock is on its own file, not rob1.lock, so it nests under any caller's shared hold of that.

### Origin
Promoted from backlog: B-5S4AF5EBEST2BS4L A run that needs unpacked assets gets them one way, not by running the whole suite

### Why
A deploy from a checkout whose build folder is new (removed by hand on 2026-12-09, or by B-DFUUNZESXUD6OKLB's pruning) stops in bundle.sh with "no unpacked assets; mise run test unpacks them". On the build host the full suite is not run locally, so the fix the message names is the wrong one: the deploy-lock coder ran the suite's unpack step alone (mork-assets unpack) under rob1.lock, then deployed.

### Notes
- The refusal is written four times in three wordings: scripts/bundle.sh:39, scripts/fixtures.sh:56, scripts/ui-screen.sh:18 and scripts/frames.sh:105. One way per thing: one helper (env.sh) that unpacks the pinned packs when they are missing, or one refusal naming one unpack command (a mise task), used by all four.
- A build that a deploy depends on makes its own inputs: deploy's build could unpack as it builds.


## Next
Write assets_unpack and assets_needed in env.sh, the lock in mork-assets unpack, and move every caller to them.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
