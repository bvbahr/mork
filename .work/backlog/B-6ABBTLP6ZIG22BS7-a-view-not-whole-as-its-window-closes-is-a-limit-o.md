---
created: 2026-12-09
priority: '3'
---

# B-6ABBTLP6ZIG22BS7 A view not whole as its window closes is a limit of the view trial, not a void

## Why
A view rung run whose view is not whole as its measured window closes ("not whole at close") is void by frames_judge (scripts/frames.sh), so a view too far for the machine to keep whole ends the view trial void after three, not as a limit. The join cap already reads the analogous case, a window that never opened, as a limit (`capped-join`, verdict.rs `join_capped`).

## Notes
task/trial-driver. Not seen yet: the reference machine's four view trials (9 rung runs each, to 192 m) had no void rung run. If a trial shows it at the top rungs, judge it as the join cap is judged (tools/harness/src/trial/rung.rs), by the void rule alone: only where the run's own gate finds no other reason.
