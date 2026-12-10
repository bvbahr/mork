---
phase: execute
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - a configured actor model is identified by its pack and id, as manifest.rs#doll_files and the fixtures' reference match it, and the manifest's resolve refuses a model with more than one candidate
  - a test shows reversing the manifest's entries changes nothing, and one shows a duplicate refused; the 'in asset pack q, not in p' refusal and its test still hold or are restated
  - mise run check and the full mise run test pass; CI green on both jobs
---

# task/model-identity

## Purpose
Make which model is drawn independent of manifest order (D-KRHM3ETE3FE6CWUA: an ambiguous model is an error).

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-4TXX7Z7E422W6WE4 A configured actor model that the manifest lists more than once is refused

### Why
Manifest::resolve (core/src/actors/manifest.rs) takes the first mob and the first doll with the model's id, so which of two entries is drawn, or whether the model resolves at all when the id recurs in another pack, depends on manifest order. D-KRHM3ETE3FE6CWUA makes an ambiguous model an error. The pinned release has no duplicate today.

### Notes
Settle what identifies a model first: pack and id, as manifest.rs#doll_files and tools/fixtures/reference.mjs match it, or id alone, as resolve does. Then refuse more than one candidate, with a test that reversing the entries changes nothing. Matching on pack changes the "is in asset pack q of the release, not in p" refusal and its test. From overarching review 21.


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
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
