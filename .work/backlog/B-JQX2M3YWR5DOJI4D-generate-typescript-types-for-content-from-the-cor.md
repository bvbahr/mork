---
created: 2026-12-12
---

# B-JQX2M3YWR5DOJI4D Generate TypeScript types for content from the core's Rust types

## Why
Content modules are typed by the overlay's own generic types and by inference, with the run-time check where those give up; schema mistakes are caught at the compile by the core's validation. Types generated from the core's Rust types would type-check a module against the engine's own, as scripts/header.sh does for the C client (PILLARS, typed moddability), at the cost of a generator to keep in step.

## Notes
Owner, 2026-12-12, ts-content sheet (types = backlog): not in slice/ts-content (U-JR35TPL2BSYVAEPD); the slice keeps its output byte-identical and adds no schema mirror. Hand-written types are rejected, as they would drift from the Rust types.
