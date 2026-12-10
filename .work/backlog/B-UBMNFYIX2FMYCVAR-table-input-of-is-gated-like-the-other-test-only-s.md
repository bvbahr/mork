---
created: 2026-12-08
---

# B-UBMNFYIX2FMYCVAR Table::input_of is gated like the other test-only surfaces

## Why
A test-only call in the core's public surface is API a client could come to use, and it breaks the core's own rule that its test surface sits behind a feature.

## Notes
From overarching review 4 (H7), 2026-12-08. core/src/actors/table.rs#Table::input_of is pub and ungated, and only tests call it; gate it as the core's other test-only surfaces are (the `test-hooks` feature, or one of its own as capi's `test-inputs` gates `Actors::input_at`).
