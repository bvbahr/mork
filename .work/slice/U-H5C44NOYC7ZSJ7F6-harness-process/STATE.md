---
phase: initialize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - 'TODO: person and/or agent'
created: 2026-12-14
success_criteria:
  - 'TODO: observable outcome that proves this unit is done'
---

# slice/harness-process

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-TFJJWMMNKLCORSTS Harness step 2: the process layer and every script that uses it move into tools/harness

### Why
task/harness-language's step 1 moved the measurement law into tools/harness. Its design's step 2 is the process layer: env.sh's server_start, server_log_address, server_log_fresh, window_client and display_refresh_hz become the harness's supervisor (one type that owns a process group and kills it on drop, on a panic and on a caught signal, and one wait for a log line with a deadline), and every script that uses them moves with them: client-test, window-ui, window-smoke, ui-screen, play, frames with its frame runs, window-play, pitch, doll-close and doll-grounded. The shell's one EXIT trap per shell, four ways to start a server and six wait-for-a-line loops go with it.

### Notes
- Its own unit, after step 1 (merged). Read task/harness-language's DESIGN.md first (`dev-proc dig U-TVC5SXMRLGBEEUFG`): Approach, Migration, and the records to repoint under "Records the lead edits", Step 2.
- Absorbs B-MAD5VM4UTP2MHXDP: one helper starts a server (met by construction), plus two non-supervision requirements to carry over when moving `client-test`: (1) session-lifecycle scenarios run on `test` (or a `test` overlay, keeping `base` only where a scenario checks the base world and saying why, D-AMIDXHPWYNKEHYTE), and (2) scenario process deadlines come from content or suite limits rather than hardcoded `60` s.
- The starts return their failure to the gate since task/gate-startup (D-V5L3RY3OGNJDL3DT's Consequences); step 2 keeps that contract.
- The scenarios are harness subcommands, not nextest tests.
- Owner (check-speed design sheet, 2026-12-14): run next once check-speed stage 1 merges.
- From check-speed (U-ZKIHKPRSIUMY22VY): splitting env.sh so frames.sh no longer pulls the whole library would also cut about 17.6 CPU-s of shell-library re-analysis in lint-shell.sh's analysis mode.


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
- 2026-12-14 initialized
