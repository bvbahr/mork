---
created: 2026-12-05
---

# B-SBHINB5CTBPSP2HO Tighten the two walk tests that guard less than their names

## Why
Two walk tests guard less than their names say.

## Notes
- The slow case of the determinism test relies on a sleeping thread being behind; it can only fail if that thread is never late.
- The late-input scenario's upper bound can hardly fail; the pilot unit test is the real guard. A sim-level test that pushes a late input and checks the tick it applied at would close it.
