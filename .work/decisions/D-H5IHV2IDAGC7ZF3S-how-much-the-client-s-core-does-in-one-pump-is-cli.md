---
status: accepted
importance: structural
date: 2026-12-08
read_if:
  - you add work the client's core does in a pump, or change how much of it a pump may do
  - the view distance loads too slowly, or a pump goes over its share of the frame
refs:
  - core/src/content/client.rs#MorkPumpLimits
---

# D-H5IHV2IDAGC7ZF3S How much the client's core does in one pump is client content, held to the mechanism's bounds

## Context
The core's pump drains events, takes worker completions, follows the view distance and remeshes, each bounded per pump so the pump stays within a main-thread system's 3 ms (D-CBCY4M2MH23FPM7A). The bounds were constants in the C API; loading the whole view distance needed several of them raised, and raising them fourfold took a pump past 3 ms on the reference machine.

## Decision
Each per-pump bound is a field of the client's content (pump), checked at load against limits of the mechanism itself; the client hands them to the core at core init (`MorkConfig::pump`), and the core holds what it is handed to the same bounds.

## Why
The bounds trade load time against the frame (L-EOVEURXNV3KQTXUJ): how fast a view distance fills is a tuning value for a machine and a view distance, not a mechanism, so it is content (PILLARS: content holds the values). Measured runs can vary them by naming only what they change (D-AMIDXHPWYNKEHYTE), and a change needs no rebuild.

## Consequences
A content edit can take a pump over its share; the frame run on the reference machine is what judges a change to them.
