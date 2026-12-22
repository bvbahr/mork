---
status: accepted
date: 2026-12-23
read_if:
  - you change how far a slope may reach, or what a mesh job holds round its chunk
refs:
  - core/src/world/slope/reach.rs#MAX_RUN
---

# D-YR6UYGBBHENUUF34 The content's longest run bounds the runs that blocks name as well as the marks

## Context
A client works slopes out for itself from the blocks and marks it holds, and a mesh job holds one chunk round its own.

## Decision
The server's cap bounds both the runs its blocks name and the marks, and the replica hands it to every mesh job.

## Why
What a client draws then cannot reach past what a job holds, whatever the content says, and cannot differ from what movement walks on.

## Consequences
A longer run than the bound is content's error at load, and no runtime case.
