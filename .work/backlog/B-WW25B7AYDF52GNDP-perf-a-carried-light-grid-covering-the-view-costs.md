---
created: 2026-12-10
priority: "2"
---

# B-WW25B7AYDF52GNDP perf: a carried-light grid covering the view costs terrain less on the GPU, so seven carriers sit inside the budgets

## Why
task/glow-shade merged overlapping carried lights on the CPU, which halved seven carriers' cost on the reference machine (GPU p99 18-19 to 13.95-14.72 ms, terrain 9.3-10.1 to 6.27-7.78 ms), but left them at the budget line (GPU 14, terrain 7; one walkers run of four inside both). A grid covering the view costs terrain about 2 ms p99 however many lights it holds, and the walkers' 24-voxel row is at least 2 grids, so merging alone cannot go further. Owner 2026-12-10 (drive-calls/2026-12-10-glow-merge, seven-at-line: merge-then-gpu): merge now, a follow-up makes a view-covering grid cheaper on the GPU.

## Notes
- Candidates: cheaper sampling per fragment (fewer taps, the coarse copy only past a distance), skipping fragments outside a grid's lit box early, or a smaller grid with the coarse copy carrying the far part.
- Judge with the walkers run interleaved against main on the reference machine (L-OKVYIDJNZLCOUX5O), or in the world/frame scenarios once slice/test-shape lands them.
