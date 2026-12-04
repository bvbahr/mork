---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - One mise task builds the release bundle here (binaries, content and the scripts a run needs), copies it to rob1 into a folder named by unit and commit, runs a named bench or check there, and brings the logs back
  - 'The bundle''s binaries run on rob1 with only a shell and its GPU driver: no mise, cargo, zig or git used there'
  - The client shot and the scenario suite's headless part run on rob1 through it, and their logs land locally
  - 'No host name or path is written into the repo: the target comes from the host''s own config or an argument'
---

# task/deploy-rob1

## Purpose
Measure on rob1 the binaries built here, so rob1 needs no toolchain and runs never wait on a build there

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-WO2TYSL3V5FJNEGE Deploy built bundles to rob1 instead of building there

### Why
Owner's idea (2026-12-04). Building on rob1 drags the whole toolchain and the repo's history there (git bundles, mise installs, cmake pins, a worktree per unit), makes every rob1 run wait on a slow build, and measures a binary nobody ships. The foundation's builds are already portable: zig cc with a checked glibc 2.31 floor, no CPU-specific flags, so this host's i7-11700KF builds run on rob1's i7-6820HQ.

### Notes
A mise task that builds the release bundle here (binaries plus content and the bench and check scripts the run needs), copies it to a folder named after the unit and commit on rob1, runs the named bench or check there, and pulls the logs back. rob1 then needs only a shell and its GPU driver. Sanitizer runs stay on the build host, since their runtimes tie them to its compiler. Belongs right after foundation merges, before the composer or world slices measure on rob1. The UI spike's ImGui and Luau build is not on zig yet, so spikes keep the current way.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Branch a7d063c: mise run deploy <unit> bench|shot|client-test builds a bundle laid out like a built checkout (61 MB unstripped), ships it to MORK_DEPLOY_HOST under <unit>-<commit>, runs it, brings logs back. On rob1: shot visit OK (xvfb), client-test's four scenarios pass, bench 402 ticks none missed; 9 s, 9 s and 24 s start to logs back with a cached build; rob1's non-interactive PATH has no mise, cargo, zig or git. check passes. Opus review pending.
- After the Opus review (cleanup, fresh logs, provenance, loud failures, pinned paths, validated inputs, BatchMode, one run list) and the owner's call: shot on rob1's real display through MORK_DEPLOY_ENV='MORK_DISPLAY=:0 DRI_PRIME=1', 1916x1041 PNG, visit OK, the client had renderD128 (AMD 0x1002) and libdrm_amdgpu loaded; client-test's four scenarios pass; a SIGTERM mid-bench exits 143 and leaves no process or folder; bad unit, '..' folder and unknown run refused with exit 2; target folder and its root removed after each run; 11 to 18 s start to logs back; 61 MB bundle. Merged as fdd3368; on main (own build folder) setup, check and test pass, suite 14 s of 120.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: measurements on another machine run a shipped bundle on its real display, by the owner → D-ZPKOLVF6FK4D3ZIK
- [x] learning: a run that must die with its connection needs an explicit process-tree kill → L-DC3NCOM2VDYIVQR5
- [x] learning: rob1's display runs on the Intel iGPU; the Radeon needs DRI_PRIME=1 → L-DVZIEHVJRWR6FUZY
- [x] backlog (perf): the client logs its GL renderer → B-IONVWBZVQJMDDAOV
- [x] backlog (perf): shrink the 61 MB bundle → B-QC7NA3U4P2F2E7IH
- [x] backlog: deploy checks the target's tools first → B-QLU5LWHEUFGURL27
- [x] backlog: the EGL device display for shots → dropped, superseded by the owner's real-display call
- [x] process: AGENTS.md's Drive test line now names `mise run deploy` for rob1 measurements
- [x] perf: done: no build or toolchain on rob1, logs back in one tar stream, the shot a hardware frame on the Radeon, 11 to 18 s start to logs back. Not done: bundle stripping (B-QC7NA3U4P2F2E7IH). Gaps: the client does not log which GPU drew (B-IONVWBZVQJMDDAOV); vsync and the compositor are in no timing yet, accepted until slice 7 measures frames on rob1.

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 owner: runs on rob1 use its real display, not xvfb or a headless EGL display (2026-12-04)
- 2026-12-04 phase execute → finalize
