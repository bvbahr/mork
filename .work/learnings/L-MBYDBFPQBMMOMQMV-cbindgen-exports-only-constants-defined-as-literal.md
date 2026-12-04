---
date: 2026-12-04
read_if:
  - you expose a core constant or array length in the C header
refs:
  - capi/src/settings.rs
---

# L-MBYDBFPQBMMOMQMV cbindgen exports only constants defined as literals in the capi crate

## Observation
A constant re-exported from mork-core, or computed from one, does not reach the generated header, while the array lengths that use it are written by name.

## Why it matters
Every size C must see is declared again in capi, and a compile-time assertion holds each copy equal to the core's, so the copies cannot drift.
