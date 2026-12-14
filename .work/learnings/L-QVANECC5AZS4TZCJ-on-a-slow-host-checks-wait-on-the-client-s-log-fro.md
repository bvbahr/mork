---
date: 2026-12-04
read_if:
  - you write a check that drives a running client
  - a check passes here and fails on a slower host
refs:
  - scripts/env.sh#log_fresh
  - tools/harness/src/process.rs#spawn_logged
  - tools/harness/src/window.rs#WindowClient::start
---

# L-QVANECC5AZS4TZCJ On a slow host, checks wait on the client's log from an emptied log, run without fixed lengths, and size fixtures for the slowest build

## Observation
- Fixed sleeps and run lengths, tuned on a fast host, failed on rob1, where the client started in 4.3 s under Xvfb and ASan slowed scripts several times over.
- A wait on a log that still holds the last run's text matches at once, and the signal it then sends reaches a client with no handler yet, which dies.
- A fixture that must fit a time budget (the pause check's busy script) blew the budget for its own cost under ASan on rob1.
- Headless frames run unpaced, so a bench bounded by frames timed the script thread for only a few dozen frames; it needs a wall-time bound.
- Repo scripts may rely only on POSIX tools and what setup provides; a tool present on one host (waitfor) broke every check on another.

## Why it matters
rob1, the reference machine until 2026-12-09, was the slow one, so a check that held only on a fast host failed exactly where measurements were taken.
