---
created: 2026-12-11
---

# B-3QG5W2WGPMNNQL4I Perf: the trial poll's pass grows with the rung run's threads

## Why
perf. The trial poll's pass reads one children list for each thread of the rung run (`tools/harness/src/trial/rung.rs#Find`), so its cost grows with the run's threads: 1.08 ms of CPU a pass on the reference machine's view trial, about 0.4 % of one thread at a pass every 250 ms. A run with hundreds of threads would make a pass cost a few ms again, the full scan's order (7.4 to 9.6 ms).

## Notes
- perf: matters once a pass on the reference machine passes about 3 ms (`polls.cpu_us` / `polls.count` in a trial's report); below that, leave it.
- Where it came from: task/poll-subtree (U-3WTB5CTBAC2SBPKF), L-VCVFIH5LDN32DY64.
