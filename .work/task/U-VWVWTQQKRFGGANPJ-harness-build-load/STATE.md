---
phase: finalize
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - measure-test's --harness-build case that must count passes on a loaded host, and its busy case is still judged void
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
Nothing: it closes.

## Evidence
- task/harness-build-load 90a6854b: check, analysis and the suite (2291) pass on gpc21 at a load of 23 to 54. The failure was not reproduced: the script passed eight times out of eight with the old limit and with the new one. The cause is read off two suite logs that failed: 100.3 % over 0.1 s and 104.3 % over less than 0.05 s, where a thread's clock ticks are 10 ms.
- Its review (shelf `briefs/harness-build-load-review-result.md`) left one low point, which the lead leaves: a stall of some 200 ms between the two reads of a stamp would still void it, as it would the script's other cases.
- Merged as 435b3d79, main's CI green (51533008909).

## Harvest
