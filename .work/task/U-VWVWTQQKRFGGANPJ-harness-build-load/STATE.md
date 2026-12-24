---
phase: execute
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - "measure-test's --harness-build case that must count passes whatever the load of the host it runs on, and its busy case is still judged void"
---

# task/harness-build-load

## Purpose
The suite must not fail on a change because the host it runs on is busy with other work. It blocks the horde's merges: two of three suite runs of task/straight-walk were voided by it on 2026-12-24.

## Scope
In: the limit on other processes' CPU that `scripts/measure-test.sh` gives its `--harness-build` cases.
Out: the limit a real measured run is judged by, and the build check of the clean link, which fails on a loaded host too (B-7YR3YQS5MOCVVG4Q).

## Context & constraints
The case runs the real void judge, which reads the CPU of the host the test runs on. The limit it was given, 100 %, can be passed: the share is worked out from clock ticks and a wall time read apart, and 102.9 % was seen (2026-12-22, task/ramp-modes). The script's other cases that must count are given 1000 %, which no share comes near.

From B-Y24TB653ZKTTFV66 (2026-12-15), which also noted, not reproduced: in the merge where it was first seen, main's content folder lost the new playtest set and kept a deleted one, as if a second content compile from the old tree ran at the same time.

## Next
The limit is raised on task/harness-build-load; then its check on a loaded host, a review and the gate.

## Evidence

## Harvest
