---
phase: execute
parent: U-CK4FWCSFXCHETKT3
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - Three judged runs at 840e3908 and three at its first parent, none void, logs kept, figures in Evidence against the slice's marks
  - The window scenarios' shots at both commits side by side through dert, with runs drawn per viewpoint
  - The slice's perf Harvest line written, and B-5BSNA24YH4RO4SWN noted with the terrain-pages figure
---

# task/cull-judged

## Purpose
Judge slice/terrain-cull's sector cull on the reference machine: three frame-unsynced runs at task/sector-cull's merge 840e3908 interleaved with three at its first parent, plus the window scenarios' shots side by side (PLAN.md task 2).

## Scope
In: the six interleaved `frame-unsynced` runs on the reference machine (the slice's DESIGN, How the three judged runs are taken), their viewpoint shots side by side with the runs drawn at each, the Evidence table against the slice's marks, the slice's `perf:` Harvest line, and the terrain-pages figure for B-5BSNA24YH4RO4SWN.
Out: DESIGN's Risk levers (planned only if a run misses a mark); main's daily `scenarios` run after the merge (the slice's finalize cites it).

## Context & constraints
- Both commits are deployed from detached worktrees of their own, so each bundle's provenance names its commit and nothing is committed in a checkout while it deploys (L-7AXGZLQWRJYLKZRV).
- Each run's logs are copied out before the next (L-F6CYOPBOJF6EGS23); a void run (exit 3) is kept aside and run again (D-V5L3RY3OGNJDL3DT).
- The viewpoint shots are the `frame-unsynced` runs' own (`frames_shoot`, the viewpoints of `content/local/view.libsonnet`), with the runs drawn the client prints at each.

## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
The six runs are under way, base first; then the table, the shots and the perf line.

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
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
