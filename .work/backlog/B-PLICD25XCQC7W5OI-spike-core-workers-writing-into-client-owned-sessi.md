---
created: 2026-12-04
---

# B-PLICD25XCQC7W5OI Spike: core workers writing into client-owned session blocks

## Why
The boundary has only been exercised with the API thread writing into session blocks. The heavy work lives on the core's workers (D-WAITJHUJJGGWCIPM), so chunk and mesh output must land in client-owned slots with per-slot state, variable-size output views and cancellation on disconnect. Unproven until spiked.

## Notes
TODO
