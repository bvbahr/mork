---
phase: finalize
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
Review's changes; merge origin/main in; CI on the tip; merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- One way (f2228ea1): `rg -n "unpacks them|mork-assets.*unpack|\.unpacked" scripts mise-tasks test-support capi server` finds only env.sh's assets_unpack and assets_needed, the test support's assertion naming `mise run assets`, and a comment of fixtures.sh's; bundle.sh, fixtures.sh, test.sh and the build and assets tasks call assets_unpack; frames.sh's frames_shoot and ui-screen.sh call assets_needed. shellcheck as check.sh runs it: clean.
- On rob1, this worktree's build folder new (cargo only): `MORK_SOFTWARE_RENDER=1 flock -s rob1.lock scripts/ui-screen.sh` exits 1 with "ui-screen: no unpacked assets in …/0bdeaf2fd2ec/assets; mise run assets unpacks them". After content.sh, `flock -s rob1.lock scripts/fixtures.sh` printed "unpacked v0.16.0 into …/assets" and made the fixtures (135 low-level, 220 orchestrated, 9 doll), exit 0, 6 s. `mise run assets` then, with the folder unpacked: 1.5 s, content.sh included, nothing unpacked.
- Deploy: with assets/ moved aside, `mise run deploy unpack-once doll-close`, bare: bundle.sh printed "unpacked v0.16.0 into …/assets", the run passed on the reference machine (sessions clean 1, other processes 0.4 % of CPU, governor powersave), "deploy: doll-close took 140 s from start to logs back, exit 0"; logs in …/0bdeaf2fd2ec/deploy/unpack-once-f2228ea1be/doll-close.
- Review's Must: frames_shoot checks before its shift. With assets/ moved aside, `MORK_SOFTWARE_RENDER=1 flock -s rob1.lock scripts/pitch.sh` exits 1 with "pitch: no unpacked assets in …/0bdeaf2fd2ec/assets; mise run assets unpacks them".
- CI 48250361418 on 3282004a (main merged in, the review's changes): green (linux 9m52s, windows 2m58s).
- CI 48247456334 on f2228ea1: green (linux 12m43s, its check and the suite, the suite's "unpack assets" step now assets_unpack and the step count unchanged; windows 2m59s).
- Race: `cargo test -p mork-assets two_unpacks_into_one_folder_at_once` (four threads into one folder) passes; with the lock line commented out it fails on the count of unpacks, so it proves the lock.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: the pinned asset packs reach a build folder one way, env.sh's assets_unpack (mork-assets unpack, locked on <dir>.lock), called by every build or deploy step that needs them; a run that must not unpack (a bundle's, a measured one) refuses with assets_needed, naming `mise run assets` (refs: scripts/env.sh, tools/assets/src/unpack.rs#unpack)
- [x] perf: no runtime surface: the change is in build and deploy steps. Each assets_unpack costs one cargo run start and a digest of the cached packs: on rob1, mise run assets on an unpacked folder took 1.5 s, content.sh included; fixtures.sh from no unpacked assets took 6 s, the unpack included; the doll-close deploy that unpacked in bundle.sh took 140 s start to logs; a build folder with no cargo output first compiles mork-assets and mork-core in dev: 37 s from empty (load 8 to 11 on 8 cores), 11 s after content.sh's dev build of mork-core, which a deploy already makes (load 28). Not moved to release: content.sh already pays for mork-core in dev, and build.sh's release build is the only release cargo environment, so a second release caller would rebuild that tree. One run each, no baseline. No gap left.
- [x] backlog: fixtures.sh, run alone on a new build folder, still stops on the uncompiled base set ("content.sh compiles it"); with --key it compiles the set itself, so a make could too, by the same rule a build makes its own inputs

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 harvested: decision D-6APLHSJFZUOZ2F3A; backlog B-6LPXADBCL3XNCFBZ. perf: assets_unpack is one cargo run start plus a digest (1.5 s with content.sh); a fresh build folder's first call compiles mork-assets, 11 s after content.sh's dev build, 37 s from empty, one run each on a loaded rob1
- 2026-12-09 phase execute → finalize
