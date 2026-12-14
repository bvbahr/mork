---
status: accepted
importance: structural
date: 2026-12-13
read_if:
  - you open, rewrite or inspect a world save from a server or a tool
refs:
  - server/src/storage.rs#WorldLock
  - server/src/operator.rs#remove_character
  - server/src/storage.rs#WorldFile
---

# D-HHRH7NGCYLXYZEGC One owner per world: an exclusive lock taken before reading and held until the writer stops

## Context
A data folder holds one world, and both a server and the offline operator command rewrite it.

## Decision
Whoever opens a world takes an exclusive, nonblocking OS lock on a stable lock file beside the save before reading it, and holds it until its writer has stopped. A second owner is refused, not queued.

## Why
Atomic publication keeps each file whole but says nothing about whose file wins: a stale second server would overwrite newer play with its older image, and a server running beside an operator removal would publish the removed character back. The lock sits on its own file because the save itself is replaced by rename, which would leave a lock on the old file guarding nothing.

## Consequences
Any tool that changes a saved world goes through this lock, and a second server on the same data folder fails at startup with the lock error.
