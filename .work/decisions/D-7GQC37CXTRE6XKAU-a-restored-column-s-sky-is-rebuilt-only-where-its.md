---
status: accepted
date: 2026-12-13
read_if:
  - you change how sky light is rebuilt after a restart
  - you compare a live and a restored store
refs:
  - core/src/world/sky.rs#restore_column
---

# D-7GQC37CXTRE6XKAU A restored column's sky is rebuilt only where its blocks change a height from the seed's

## Context
Sky light is derived and never saved (D-X64KZJS6PXJEYSZI), so a restart rebuilds it from the restored chunks and the seed. The edits that led to a chunk's blocks are not restored, only the blocks.

## Decision
On restore a column gets a sky record only where the restored blocks change a height from the seed's; other columns keep the seed's sky.

## Why
The save holds the blocks, not the edits that made them (D-XKHGXTMKAA3T5NQO), so the only thing a restore can test is whether the blocks now differ from the seed. A record where no height differs would describe the seed's sky again.

## Consequences
A live store keeps a column's record after its height returns to the seed's, so a live and a restored store may differ in which columns hold records; compare them by light, not by records.
