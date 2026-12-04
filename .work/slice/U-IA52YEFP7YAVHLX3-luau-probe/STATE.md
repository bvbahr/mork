---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - The UI spike's inventory runs with Luau as the host behind the same seam (view model, intents, tree, draw list), passing the same checks
  - The adversarial cases are recast for Luau (runaway loops, deep and shared trees, memory pressure, long built-ins) and the host stops or parks each within budget
  - Script frame and GC are measured headless on rob1 against Janet's 0.96/1.19 ms p50/p99
  - The view model and intents are typed for mod authors, and the outcome is a decision that confirms or supersedes D-LA45IPBMOXEW5VSL
---

# slice/luau-probe

## Purpose
Decide the UI host language before any real screen is built, for authors who are modders and LLMs, not the owner.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-YSDGZNZBT5MUJNM4 Probe: Luau as the UI host on the UI spike's seam

### Why
The UI host language is Janet provisionally (D-LA45IPBMOXEW5VSL). The owner will not write UI code; modders and LLMs will, which favours a typed, widely known language, and Janet's hardest host work is specific to it (L-7GLUWSJLDEN4EJDI). Luau's advantages are from its documentation only.

### Notes
A slice beside shared-world's early waves, decided before any real screen. Swap only the host layer of spike/ui (view model, intents, tree, draw list, checks and bench carry over) and port the inventory script. Recast the adversarial cases for Luau (runaway loops, deep and shared trees, memory pressure, long built-ins), measure script frame and GC on rob1 against Janet's 0.96/1.19 ms, and try typing the view model and intents for mod authors. Luau needs a C++ toolchain, which Dear ImGui already brings. Outcome: a decision that supersedes or confirms Janet.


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
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
