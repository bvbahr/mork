---
phase: initialize
awaiting: owner
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-07
success_criteria:
  - Block ids, worldgen's reference to blocks and where the pipeline runs are decided and recorded (review F6)
  - Base content compiled through the declarative pipeline holds the block palette, worldgen's shape numbers, spawn kit, glowstick and the zombie's kind and perception values
  - A new block added in content needs no code change, proven by a test
  - Tuning a value keeps the structural identity and changes the full digest, proven by a test
---

# slice/content

## Purpose
Slice 5b of shared-world's PLAN.md: the declarative pipeline and the base content that holds every value the milestone uses.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
Held for the owner's calls on /opt/coding/share/mork/drive-calls/2026-12-07-content.ask.json (block ids, worldgen's block references, where the pipeline runs, and six smaller calls). The design pass recommends sorted namespaced names, a worldgen role table and a build-time compile; once answered, record the decisions and start the implementation, whose first step is splitting core/src/content.rs with no behaviour change.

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
- 2026-12-07 initialized
- 2026-12-07 design pass and an Opus review of its calls done; the review corrected facts, moved the unread values to slices 10 and 12, and added the schema-conventions and test-content calls; notes for the slice: pin worldgen by block name, a declared maximum of block kinds, integers past 2^53 as strings, rsjsonnet 0.5.1 or go-jsonnet as the evaluator, the 5c cache key (structural identity or digest) is open
