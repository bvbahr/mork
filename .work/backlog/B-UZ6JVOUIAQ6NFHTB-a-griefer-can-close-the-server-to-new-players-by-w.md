---
created: 2026-12-10
---

# B-UZ6JVOUIAQ6NFHTB A griefer can close the server to new players by walling seat 0's spawn

## Why
task/spawn-next-column (U-EUOQQ7XVDVGEKYJS) declines a join whose seat finds no column with room within its search (`Full::Walled`), since any placement left would be in rock (owner, spawn-standing: "as long as we don't place them inside a block"). A seat stays walled while it is the first vacant seat, and seat 0 usually is: three one-voxel pillars to the world's top, at x−3, x and x+3 on seat 0's row, decline every new join.

## Notes
Owner's call (needs: owner). Options:
- try the next vacant seat before declining, at up to capacity.players times the search cost;
- search wider;
- limit how high anyone may build over a spawn row.
Also: `stand` now treats the world's floor as no ground, so a content world with no ground at all would decline every join.
- owner 2026-12-10 (drive-calls/2026-12-10-spawn-walled): next-seat; task/spawn-next-column builds it, closes this at its merge
