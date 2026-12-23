---
date: 2026-12-23
read_if:
  - you add a pub const to a type of mork-core or mork-capi
refs:
  - core/src/protocol.rs
---

# L-MYS4LCW67CK4WUHI cbindgen puts a pub associated const of an internal type in the C header

## Observation
cbindgen exports every `pub` associated const it can read, those of types the C side never sees among them. `pub(super)` or `pub(crate)` keeps one out of `mork_core.h`.

## Why it matters
A const meant for the core alone otherwise becomes part of the C interface, and its rename a change of that interface.
