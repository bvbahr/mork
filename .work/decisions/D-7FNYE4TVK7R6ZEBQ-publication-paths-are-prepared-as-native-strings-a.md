---
status: accepted
importance: structural
date: 2026-12-13
read_if:
  - you add a recurring filesystem call to a frozen thread
refs:
  - core/src/publication.rs#Publication
  - server/src/storage.rs#WorldFile::path_bytes
---

# D-7FNYE4TVK7R6ZEBQ Publication paths are prepared as native strings at startup

## Context
Static allocation (D-PSG42SGCEEZ762OS) holds for the sim and the writer after startup. Capture and encoding were already allocation-free.

## Decision
The draft and committed paths are converted to the platform's native strings once, at startup, and their byte count is logged beside the capacity block rather than counted inside `block_bytes`.

## Why
The standard library converts a path to its native form on each filesystem call, which can allocate for long paths, so each periodic publication would allocate though nothing it writes does. Preparing the names once moves that into the frozen footprint, and keeping the system calls in one core type keeps the platform split in one place.

## Consequences
A new recurring file operation on a frozen thread goes through a prepared name too.
