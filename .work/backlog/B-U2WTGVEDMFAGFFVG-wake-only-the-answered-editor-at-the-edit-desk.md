---
created: 2026-12-05
---

# B-U2WTGVEDMFAGFFVG Wake only the answered editor at the edit desk

## Why
Many editors no longer starve the desk: the sim serves its cap under one try-lock and wakes the callers once after (`Desk::serve`, L-HFXCOUCPQLTQPASI). What remains is the callers' own wake-all: each collecting caller's notify_all in `Desk::call` (server/src/desk.rs) wakes the other callers to find their reply not there. It costs the callers' threads, not the sim.

## Notes
- Wake only the editor whose request was answered, or hand replies through per-request slots.
- Measure with 32 editor threads against 4 before and after.
