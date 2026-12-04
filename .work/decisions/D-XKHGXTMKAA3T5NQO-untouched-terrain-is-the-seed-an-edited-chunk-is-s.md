---
status: accepted
date: 2026-12-04
read_if:
  - you store, save or stream world edits
  - you change the save format or worldgen
refs:
  - .work/project/U-BG2G5L2AFA3Y5FQD-mork/riff/review-1.ask.json
---

# D-XKHGXTMKAA3T5NQO Untouched terrain is the seed; an edited chunk is stored whole and versioned, and diffs are a wire encoding only

## Context
The owner chose, in review-1 of the founding riff, an identity of save format, worldgen version and content identity, with edited chunks stored whole. D-D6P6OYIFXHKOTV7Z recorded the identity but its context still speaks of edits stored as diffs against the seed, and the store is written in shared-world before the save is.

## Decision
- Terrain nobody edited is not stored: it is the seed and the worldgen version.
- A chunk once edited is stored whole, with a version that rises on every edit.
- A diff against the generated chunk is only a wire encoding, chosen per message for size; it is never what the store or the save holds.

## Why
- A stored diff depends on the generator that produced its base, so any worldgen change would corrupt every edited chunk; a whole chunk does not.
- Save size then grows with change, not with exploration.
- A versioned whole chunk is the same thing the protocol replicates as state (D-X64KZJS6PXJEYSZI), so streaming, refetch after a gap and the save share one form.

## Consequences
- The save is serialisation of the store plus the identity checks.
- A heavily edited world grows by one whole chunk per edited chunk; its size per chunk is measured when the store is written.
