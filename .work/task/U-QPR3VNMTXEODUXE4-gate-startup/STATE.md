---
phase: initialize
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'TODO: observable outcome that proves this unit is done'
---

# task/gate-startup

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-N5VB6TBGRMRESOSF A window that fails before its client starts is judged by the gate

### Why
window_client (scripts/env.sh) returns before it sets render_path or writes its log when content is missing or the display will not wake. frames.sh and ui-screen.sh then die on the unset variable with the stamp unended; play.sh's shot stops on a missing log, or stamps the GPU line of an earlier shot's log. D-V5L3RY3OGNJDL3DT has the verdict come before the client's failure, and the harness's stamp_end already stamps such a run headless.

### Notes
window_client sets render_path empty and truncates its log before its first return; play.sh drops its `${render_path:-}` guards, so the three callers read alike. Tests: a failed wake with no log, and with an earlier log naming a GPU, both reach the verdict stamped headless. Same contract and call sites as B-QCG4VN2KZZ4TX5TD: do them in one unit. From overarching review 21.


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
- 2026-12-11 initialized
