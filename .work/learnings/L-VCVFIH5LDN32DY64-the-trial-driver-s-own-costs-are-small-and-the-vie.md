---
date: 2026-12-09
read_if:
  - you change the harness's dependencies or the trial driver's memory poll
  - you attribute the view trial's join limit, or resize the workers' queues
refs:
  - tools/harness/Cargo.toml
  - tools/harness/src/trial/rung.rs#POLL
  - tools/harness/src/trial/rung.rs#Find
  - core/src/workers.rs#MAX_QUEUED_TASKS
---

# L-VCVFIH5LDN32DY64 The trial driver's own costs are small, and the view trial meets the workers' queue full at 160 m

## Observation
Measured in task/trial-driver.
- The harness took serde_json (no derive), already in the lockfile for tools/assets: its dev build is cold 3.9 s, warm 0.3 s on rob1, inside D-SW75FPCZYXXXX77O's 10 s and 2 s, and its release build, the one the bundle ships, cold 6.5 s, inside its 15 s.
- The driver's memory poll is one pass over /proc after every 250 ms sleep (`POLL`). Its elapsed latency is 5.1 ms a pass on rob1 with 282 processes (the first cut read /proc three times a poll, 16 ms, and was made one pass) and 7.35 to 10.33 ms on the reference machine. Its CPU, reported on every rung run (`polls.cpu_us`), is 7.4 to 9.6 ms a pass on the reference machine, all but its elapsed latency: about 3 % of one thread. The rung run's stamp counts it among others' share, as the driver is not the run. Since task/poll-subtree the pass reads only the supervisor's subtree (`Find`): 1.08 ms of CPU a pass on the reference machine's view trial (0.95 to 1.21 a run), its cost now growing with the run's threads rather than the machine's processes.
- Queue pressure: `workers::MAX_QUEUED_TASKS` is 16,384 tasks out (queued, in work, or done and not yet taken back). On the reference machine's view trial (59ddab50) `submit` refused none at 128 m, with at most 10,978 to 11,139 out; 1,441 to 1,784 a run at 160 m, the queue full (16,384 out) in every run; and 13,710 at 192 m. Refused tasks are tried again at a later pump (replica.rs `request`).

## Why it matters
The harness's builds stay inside their ceilings with serde_json, and the poll's cost is known and sits inside the others' share each stamp judges.
The queue's refusals are pressure at the first rung past the view trial's join limit, not causation: what share of 160 m's 5.2 to 5.6 s join the refusals cost is unmeasured, and the fixed-capacity variants (B-F5YAB3CRTBGGMUYX) measure it before the limit is laid on the queue or on the machine.
