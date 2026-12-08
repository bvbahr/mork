---
date: 2026-12-08
read_if:
  - you add a field that owns heap memory to the core
  - an ASan run reports a leak at the C API
refs:
  - capi/src/state.rs#shutdown
---

# L-HEC3V66A7WC7ADC4 The core is never dropped, so its heap parts are released in shutdown by hand

## Observation
The core's state lives in the block the client lends it and is freed without running drops, so a core is never dropped, in tests too. What it owns on the heap (the worker pool's parts, for one) is released by hand in shutdown; a leak there shows only under the ASan run.

## Why it matters
A heap-owning field added to the core leaks unless shutdown releases it, and only the sanitizer build says so.
