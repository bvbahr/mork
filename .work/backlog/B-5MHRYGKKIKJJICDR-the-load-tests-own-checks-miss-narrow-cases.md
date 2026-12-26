---
created: 2026-12-25
---

# B-5MHRYGKKIKJJICDR The load tests' own checks miss narrow cases

## Why
The checks around L512 and R256 spread let four narrow cases through. Each is low by its cost: the run's own figures show a load that is short for long, and a bad seed is found by the run where the quick test misses it.

- `server/tests/support/world.rs#hold_sites` compares the server's 128 by totals, so 127 and 129 cancel, and a shortfall between its outer and inner readings escapes. The samples it reports for each player show one that lasts.
- `server/tests/world.rs#catch_l512_close` takes the panic hook out for a moment before it sets its own. A server thread that panicked in between would unwind and be lost. The phase is recorded, not judged.
- `l512_seed_holds_every_site_in_interest` takes each leg of the pacing to cancel the last, while a player that jumps drifts downhill.
- `r256_spread_seed_has_ground_in_every_cell` makes its cells with the largest margin and the run with the one it has, so the run may meet a cell the test did not.

## Done-when
- What the server counts is judged for each player and tick, or called a total where it is reported
- The two seed tests take the bounds the run takes

## Notes
Found by the one verification of task/last-gates (the shelf's `briefs/last-gates-verify-result.md`); the names are that branch's until it is on main.
