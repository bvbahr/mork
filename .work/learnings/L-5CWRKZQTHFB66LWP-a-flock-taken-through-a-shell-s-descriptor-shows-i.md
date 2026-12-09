---
date: 2026-12-09
read_if:
  - you check whether a process holds a flock
refs:
  - scripts/budget.sh#budget_lock_held
---

# L-5CWRKZQTHFB66LWP A flock taken through a shell's descriptor shows in fdinfo, not under the flock that took it

## Observation
A shell that takes a lock with `exec 9>> f; flock -x 9` holds it through its own descriptor, while /proc/locks names the pid of the flock(1) that took it, which has exited. /proc/<pid>/fdinfo/<fd> lists the flock locks held through that descriptor.

## Why it matters
A check of who holds the lock reads fdinfo of the process and its ancestors (scripts/budget.sh#budget_lock_held); /proc/locks alone names a dead pid.
