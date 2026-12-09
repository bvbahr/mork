---
date: 2026-12-09
read_if:
  - you take or check a flock from a process a script starts
  - you read who holds a lock from /proc fdinfo
refs:
  - tools/harness/src/lock.rs
  - scripts/measure-test.sh
---

# L-V5YNDBTIY4ZU74UM A flock the harness takes on a descriptor it inherited stays the script's after the harness exits

## Observation
A lock the harness takes with flock(2) on descriptor 9, inherited from the script, stays the script's after the harness exits, since a flock belongs to the open file description, not to the process. So budget_wait_quiet opens descriptor 9 in shell and the harness locks it. `harness lock-held` reads the lock back from /proc/<pid>/fdinfo's `lock:` lines, which name the file as major:minor:inode in hex.

## Why it matters
The script must open the descriptor and the harness take the lock on it: a lock taken on a descriptor the harness opened would end with the harness. A check of who holds the lock compares the lock file's device and inode in fdinfo's hex form (L-5CWRKZQTHFB66LWP).
