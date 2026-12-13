---
status: accepted
importance: structural
date: 2026-12-13
read_if:
  - you change the save's layout or how a checkpoint reaches disk
  - you consider incremental, per-chunk or paged saves
refs:
  - server/src/storage.rs#WorldFile
  - core/src/publication.rs#Publication
---

# D-AFK5LZ6EBNA5JZ4Z A checkpoint rewrites the whole world image and replaces it in one atomic step

## Context
D-NBS3LU6YPYZ5Y76P bounds a crash's loss to the last flush and asks for atomic writes. Chunks, characters and mobs change together: a player builds a roof and walks under it.

## Decision
Every checkpoint is one image of the whole saved world, published by a single atomic replacement of one file. No part is replaced on its own.

## Why
Independent replacements, a file per chunk or per character, can each be atomic and still restore a character and its terrain from different moments: a roof without the character who built it. One commit point restores exactly one boundary of play and leaves no orphans to collect. The price is rewriting unchanged data each period. On the reference machine a fully dirty cut at base capacity (1024 chunks, 8.4 MB) took 26.6 ms of writer wall time off the sim and 2.3 ms of capture on it; the shared world's ordinary cuts copied at most 260 chunks in at most 0.3 ms of capture. A 10 to 30 s period absorbs that.

## Consequences
Paging beyond the declared capacities, incremental saves or backups need a commit point of their own rather than per-part files. The capture's cost grows with the edited-chunk capacity and is outside the tick figures, so a larger capacity must be measured again.
