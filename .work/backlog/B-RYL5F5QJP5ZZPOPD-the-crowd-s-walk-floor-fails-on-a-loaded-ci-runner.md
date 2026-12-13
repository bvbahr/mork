---
created: 2026-12-12
---

# B-RYL5F5QJP5ZZPOPD The crowd's walk floor fails on a loaded CI runner

## Why
The crowd's walk check failed once on main's CI (run 49019799994, Linux, at 26fcf44e): the walkers averaged 11.9 m against the 12.0 m floor (LEAST_MEAN_WALKED_M), two of them near 2 m, where 23.3 m is usual over the suite's span. The only code change since the last green main added lint attributes, and the rerun of the same commit passed (crowd 34.9 of 42.0 s), so the floor depends on something the runner's load changes. A check that fails on load alone gets rerun instead of read.

## Notes
server/tests/support/world.rs#LEAST_MEAN_WALKED_M. Find what stops a walker at 2 m under load: a late join, a wall reached sooner from a different start, or ticks the walker missed. Then judge the walk on what the sim guarantees, not on the host's timing. In the same hour, net-heap's branch CI (49021189381) had crowd at 42.4 s, over its 42.0 s target, which may be that branch's own change.
- Overlaps with B-T3QKKNJTFWB4FWHF (reproducible walker paths and falling-walker stalls in `world::crowd`): investigate both together.
