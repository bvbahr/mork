---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - 'A chunk the client generates is compared with the server''s whole 64-bit hash, also when edits overtake the answer: a test whose hash differs only in what the fold loses is sent for repair at load, and fails without the change'
  - Sections of edits keep their folded check, and the wire does not change
---

# task/generated-hash

## Purpose
A client never takes ground it made itself for the server's when the two differ.

## Scope
In: the job that generates a chunk nobody has edited, and the hash it is held against (`core/src/replica.rs#generate`, `core/src/workers.rs#build_chunk`).
Out: the sections of edits, which carry the folded check only, and the wire.

## Context & constraints
- Found by overarching review 82 (shelf review-overarching-2026-12-23e.md, finding 1). The answer for an untouched chunk carries the whole 64-bit hash. Since edit-burst (43e67f58) the replica folds it to 32 bits before the job compares it.
- It holds up D-276Z5EFVMZJ73CIW, worldgen bit-exact across platforms, a cornerstone.
- It merges as a review fix, 82:1, and is not counted.

## Next
A coder on task/generated-hash (shelf briefs/generated-hash-coder.md), then a review.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
