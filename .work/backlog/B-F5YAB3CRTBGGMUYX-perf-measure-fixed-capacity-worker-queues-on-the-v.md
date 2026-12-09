---
created: 2026-12-09
priority: '2'
---

# B-F5YAB3CRTBGGMUYX perf: measure fixed-capacity worker queues on the view trial's 128 and 160 m rungs

## Why
perf (task/trial-driver). The view trial's join limit on the reference machine is 128 m, and at 160 m, the first rung past it, the workers' queue is under pressure: 1,441 to 1,784 `submit` refusals a run (at 59ddab50; 1,292 to 2,306 at ebccdb15), `workers::MAX_QUEUED_TASKS` (16,384) all out in every run, none refused at 128 m (at most 10,919 to 11,187 out). A refusal proves pressure, not that it caused the 5.2 to 5.8 s join, so the limit cannot yet be laid on the queue or on the machine.

## Notes
Measure controlled fixed-capacity variants: the queue's capacity declared at, say, 16,384, 32,768 and 65,536, each allocated before the freeze with its footprint stated (D-PSG42SGCEEZ762OS), on the 128 m and 160 m rungs (`mise run deploy <unit> trial-view`, or the two rungs alone), to tell how much of the join is the queue and how much the machine. The result feeds the owner's call on whether to remove the queue bottleneck, and at what memory cost (each 16,384 tasks more is 2 x 64 KiB of queue words in the process block). The capacity's one home is `workers::MAX_QUEUED_TASKS` (core/src/workers.rs), held to the client's `MORK_MAX_QUEUED_TASKS` by a const assertion.
