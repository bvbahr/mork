---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - prune-builds removes (with --remove) a build folder that has no checkout record when no path whose key is its name exists, and lists it as dead without --remove
  - A folder whose checkout exists, or whose origin cannot be proven absent, is kept, as now; a test in the suite covers dead, live and unknown keyless folders
  - mise run check and the suite's steps that cover prune-builds pass; CI green
---

# task/prune-keyless

## Purpose
prune-builds proves a build folder with no checkout record dead when its checkout is gone, so dead folders made by bare cargo runs are pruned

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-3K5I5CQLJCEBRXZW Build folders made without a script carry no checkout record, so prune-builds keeps them though their checkout is gone

### Why
prune-builds.sh removes a checkout's build folder only by its `checkout` record, which env.sh writes when a script runs. Five folders (7.6 GB, 2026-12-09) had none: their key was the sha of a worktree path that no longer existed, and their builds named that worktree, so they were dead but read as unknown and were kept. A worktree whose builds were all bare targeted `cargo test` runs into the shared target never runs a script, so it leaves no record.

### Notes
- Either every way into MORK_BUILD writes the record (a cargo config or wrapper the coders use), or prune-builds also proves a folder dead when the path whose key is its name is absent, which is the same proof of absence D-KMHX already makes for a recorded path.
- One unknown folder (6a06bd3cec67, 2.9 GB) names the main checkout inside it but is not its key; its origin is unknown and it is kept.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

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
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
