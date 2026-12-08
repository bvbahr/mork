---
created: 2026-12-09
priority: '2'
---

# B-UCR4M424T5FAWCH3 A measured run waits for a quiet host before it takes the rob1 lock, and checks again under it

## Why
TODO: the need or problem, and who has it.

## Notes
- 2026-12-09: with another project loading rob1 (load 18 on 8 cores), mesh-p50's measured run held flock -x for 40+ min waiting for quiet, and every flock -s build (the keys-stop debugger, validate-one-way's targeted test) and the judged suite run queued behind it. scripts/test.sh's budget_wait_quiet waits while holding the lock by design (D-4DCUEZRCVRYPM5K4, owner quiet-rob1 = wait-quiet). Waiting before taking the lock, then judging the load again under it, keeps the owner's call (a run starts only on a quiet host) and lets builds through. Changes D-4DCU's mechanism, not its call; found by task/mesh-p50 and the lead's harness census.
