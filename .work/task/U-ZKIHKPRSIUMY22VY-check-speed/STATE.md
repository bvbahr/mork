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
Plan written at /scratch/agent1/mork/U-ZKIHKPRSIUMY22VY-plan/PLAN.md (dependency checking moved to prepare, shellcheck batched; cold slowest runner projected 62-66 s → ~51 s). Carbon reviews it (herder task check-speed-plan-review); then neon implements, first verifying clippy reuses cargo check's dependency artifacts.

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
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
