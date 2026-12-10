---
date: 2026-12-10
read_if:
  - 'you add a constant to the C API, or the header check refuses a #define'
refs:
  - capi/cbindgen.toml
  - capi/src/lights.rs
---

# L-MS3EOJMN54ODM2ZS cbindgen exports an associated const unprefixed

## Observation
An associated const on a #[repr(C)] struct is exported by cbindgen as `#define Struct_NAME`, without the MORK_ prefix, which the header check refuses; a const fn is not exported at all.

## Why it matters
Put a constant the C side needs as a free `pub const MORK_…` in the capi crate, not on the struct.
