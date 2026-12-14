---
created: 2026-12-14
---

# B-FVTK6MTMEVIS4AXG Tighten ANALYSIS_BUDGET_SECONDS from 60 s to about 45 s once 15-20 CI runs cover the slowest runner class

## Why
The owner chose to start CI's Analysis budget at 60 s and tighten it later (sheet 2026-12-14-check-speed-design, analysis-budget=sixty-now-tighten-later). A budget far above the step's time lets it grow unseen; stage 1's first CI run took 19 s, and 11 s locally.

## Done-when
15 to 20 CI runs include the slowest runner class, and the budget sits about a third above the slowest of them, near 45 s.

## Notes
TODO
