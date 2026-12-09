---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - DESIGN.md holds the friction's evidence from this repo's history (git log, records, CI runs), its root cause, 2-4 options with their cost and what each removes, and one recommendation
  - a Fable review of DESIGN.md's findings and recommendation is answered in it
  - the owner's call is on a dert sheet and recorded; follow-up work is backlog items or units
---

# task/harness-language

## Purpose
Stack retrospective, friction 3: about 2.9k lines of shell have grown into a test harness (scenarios, frames_run, server_start, ci-shots, the stamp, the quiet-host wait), and shell-shaped bugs followed (the stamp's racy index, a lost exec bit, a build that saw its checkout change). Judge whether, which part and into what (Rust in tools/, Janet via chirp, or staying shell with rules) the harness should move.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
Now: the script-mode and one-shell checks in check.sh. Step 1 of the crate waits on task/pitch, task/doll-proportions and suite-lead-time's O1 merging.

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
- 2026-12-09 owner (sheet 2026-12-09-harness): move=harness-only (the test harness moves to a Rust crate, the build glue stays shell); when=after-merges (the check.sh checks now; step 1 after pitch, doll-proportions and suite-lead-time's O1); ceiling=stated (cold and warm build-time ceiling set from step 1's first measurement, which step 1 must meet)
