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
- The driver's memory poll is one pass after every 250 ms sleep (`POLL`) over the supervisor's subtree (`Find`, task/poll-subtree): 1.08 ms of CPU a pass on the reference machine's view trial (0.95 to 1.21 a run), its cost growing with the run's threads rather than the machine's processes. Its CPU is reported on every rung run (`polls.cpu_us`), and the rung run's stamp counts it among others' share, as the driver is not the run. The full scan of /proc it replaced cost 7.4 to 9.6 ms of CPU a pass there, about 3 % of one thread, at 7.35 to 10.33 ms elapsed (5.1 ms on rob1 with 282 processes, after a first cut that read /proc three times a poll, 16 ms).
- Queue pressure: `workers::MAX_QUEUED_TASKS` is 16,384 tasks out (queued, in work, or done and not yet taken back). On the reference machine's view trial (59ddab50) `submit` refused none at 128 m, with at most 10,978 to 11,139 out; 1,441 to 1,784 a run at 160 m, the queue full (16,384 out) in every run; and 13,710 at 192 m. Refused tasks are tried again at a later pump (replica.rs `request`). By de308a6e (task/queue-counters) 160 m refused none, at most 14,603 to 14,894 out, and joined in 4.78 to 5.28 s; 192 m is the first rung to fill the queue, 7,712 to 8,495 refused a run.

## Why it matters
The harness's builds stay inside their ceilings with serde_json, and the poll's cost is known and sits inside the others' share each stamp judges.
The queue's refusals are pressure at the first rung past the view trial's join limit, not causation: what share of 160 m's 5.2 to 5.6 s join the refusals cost is unmeasured, and the fixed-capacity variants (B-F5YAB3CRTBGGMUYX) measure it before the limit is laid on the queue or on the machine.
