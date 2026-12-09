---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - the Luau analyzer's store key names the source folder it is built from (dep_dir luau's identity), so a change to the pin's paths alone does not reuse an earlier analyzer
  - one key rule across the third-party store's writers (vendor.sh, embed.sh, ui-analyze.sh)
  - CI green
---

# task/analyzer-key

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-BDVKRZ4LN3FNCF6B Key the Luau analyzer on its source folder's identity, not the commit alone

### Why
scripts/ui-analyze.sh builds the Luau analyzer from `dep_dir luau`, whose folder is keyed by the pin's commit and its selected paths (scripts/env.sh#dep_dir), but keys the analyzer's store folder on the commit alone (`dep_pin luau`) and takes a cache hit before it looks at the source. At one commit, a path selection that leaves out the analyzer's sources passes on a warm host and fails on a cold one: two keying rules for one input.

### Notes
- Overarching review 11, finding 1. Put the source folder's identity (the name `dep_dir luau` gives it, independent of the checkout) in the analyzer's description in place of the bare commit; check that changing only the pin's paths does not reuse the earlier analyzer. CI's outer cache key covers client/deps.pin, but the shared host store has no such guard.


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
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
