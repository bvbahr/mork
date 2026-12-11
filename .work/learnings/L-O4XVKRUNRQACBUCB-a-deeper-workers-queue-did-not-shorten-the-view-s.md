---
date: 2026-12-09
read_if:
  - changing the workers' queue capacity
  - the view trial's join limit
refs:
  - core/src/workers.rs#MAX_QUEUED_TASKS
---

# L-O4XVKRUNRQACBUCB A deeper workers' queue did not shorten the view's join on the reference machine

## Observation
On the reference machine the view trial's join (a static view filling from nothing) improved in no run when the workers' queue was raised past 16,384. 32,768 and 65,536 removed every observed refusal (a retried submission, not a dropped task) through 192 m, yet the 160 m join's mean was 5.96 and 5.95 s against 5.64 s, within each build's range; at 192 m the observed means were 1.64 to 1.82 s longer, on few runs. The owner kept 16,384 (2026-12-09).

## Why it matters
A full queue at a rung that breaks the join does not by itself show that the queue binds. It answers what L-VCVFIH5LDN32DY64 left unmeasured as far as net join time can: no share of the 160 m join was observed to be the refusals' cost. Since then 160 m stopped refusing on main (de308a6e, task/queue-counters) and its join fell to 4.78 to 5.28 s, while 192 m still fills the queue at 16,384.
