---
status: accepted
importance: structural
date: 2026-12-05
read_if:
  - you change skylight, column heights or their replication
  - you network something derived from blocks
refs:
  - core/src/world/sky.rs
  - core/src/replica.rs
---

# D-IS7LJOMNXTXGBNBB Skylight column heights are versioned state of their own, sent as summaries and per-height deltas

## Context
Skylight depends on the highest opaque voxel in each column, which a roof far above anything a client holds can change. A client cannot derive it from the chunks it holds, so D-DN5S2O3ILYK6OQWP gave the heights an authority, against the general rule that derived data is never networked (D-X64KZJS6PXJEYSZI).

## Decision
The server keeps each column's tops, as differences from the seed, as versioned state of their own. A client following a column gets a summary of its tops and then one delta per changed top, in version order, and repairs a gap or a mismatched digest by fetching the summary again, waiting for the next digest after a broken answer. A column the server refuses is drawn as open sky.

## Why
Light crosses chunk edges, so the heights are the one derived value a client cannot rebuild, and versioning them like any other state reuses the repair rules the chunks already prove. Open sky for a refused column errs bright, which keeps the client never darker than the sim.

## Consequences
- D-X64KZJS6PXJEYSZI's rule stands for everything else; the heights are its one named exception.
- A refused column lights its caves too; it happens only past the server's column limit, which a test ties to the client's.
- A large build sends a delta per changed top. The deltas of a column share a section, and sections share a datagram (`core/src/protocol/edits.rs`).
