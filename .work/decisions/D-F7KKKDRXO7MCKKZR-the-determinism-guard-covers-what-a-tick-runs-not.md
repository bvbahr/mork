---
status: accepted
importance: structural
date: 2026-12-12
read_if:
  - adding or moving code a sim tick runs
  - a clippy disallowed_methods error in core or server
refs:
  - clippy.toml
  - core/src/lib.rs
  - server/src/lib.rs
---

# D-F7KKKDRXO7MCKKZR The determinism guard covers what a tick runs, not whole crates

## Context
The sim's determinism (D-276Z5EFVMZJ73CIW) had no check keeping clocks, entropy, environment reads and randomised iteration out of the code a tick runs.

## Decision
Clippy denies those sources in the code a tick reads or runs: the core's rules, the sim-facing parts of actors, protocol's told position and its quantization, the content's tick rules, and the server's tick systems. Presentation, networking, tools and the content cache are left free.

## Why
A guard over whole crates would forbid clocks where they belong (telemetry, networking, client animation) and be bypassed by allows; one scoped to what a tick consumes stays strict where determinism matters. A new tick input must join the guarded set, which a reviewer checks.

## Consequences
Moving tick logic into an unguarded module silently escapes the check, so the guarded set is part of reviewing such a move. Each narrow allow inside it states its reason.
