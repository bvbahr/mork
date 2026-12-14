---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - CI's linux check runs well inside its 60 s budget on a cold cache, its step times shown before and after from CI logs
  - every lint the check ran still runs, with the same coverage
---

# task/check-speed

## Purpose
Keep CI's check inside its 60 s budget on a cold runner by making it faster, not by raising the budget

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-3OA7FRZQU4YB2RAN The check's two clippy steps run one after the other

### Why
Clippy over the workspace and clippy over the client's library take 12 s and 6 s of the check on CI's linux runner,
in series.

### Notes
- From task/check-headroom (U-DVOIX5QMA7GGPK6P): both take cargo's build lock, so running them side by side gains
  little unless the second reuses the first's artifacts. Not measured.
- Pull rule: start it when the check's budget is at risk again.


## Next
Owner chose split-now and asked to rethink where shellcheck runs (merge-time) and whether the harness belongs in shell. Opus designer writes /scratch/agent1/mork/U-ZKIHKPRSIUMY22VY-design/DESIGN.md; carbon reviews it. Neon's cuts 1-2 on task/check-speed continue meanwhile and land as the first step.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Owner on sheet 2026-12-14-check-speed (11:58Z): split-now, not close at ~51 s. Comment: shellcheck once per PR/merge is enough; is shell the proper place for these checks, re-think the implementation.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
