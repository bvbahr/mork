---
phase: execute
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - 'slice/avatar PLAN.md step 3''s done-when criteria hold: two replicas fed the same snapshot stream derive identical states per tick; a scenario takes a scripted player through idle, walk, run and jump; shots from a second client'
  - CI green on the branch
---

# task/locomotion

## Purpose
A doll moves by its gaits: the derived motion replaces table::Locomotion, with gaits, the airborne hold, the lower-body turn and reverse, fed by remotes

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
Resume the prepared Opus coder brief in /home/agent1/scratch/mork/U-HHY4JEQIQJ7DFSUV/brief.md, worktree .claude/worktrees/avatar-locomotion, branch task/avatar-locomotion. Attempted session e0da063c hit the weekly limit before work and was stopped; reset reported 21:00 Europe/Stockholm. No implementation or tests yet; another model requires owner approval under CLAUDE.local.md. Advance source-independent motion derivation without deciding doll-clips.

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
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
