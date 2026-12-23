---
phase: execute
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - A run of every test of tools/harness and tools/assets leaves no new entry in the temp folder, on success and when a test fails by a panic
  - No two users' or processes' runs can meet in one test folder
  - mise run check, analysis and test pass
---

# task/test-folders

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-WGFKGU6Z4G2T442Q The harness's tests leave their folders in /tmp

### Why
Each run of the harness's tests leaves about eighty folders in the shared temp folder, named by the process id and
never removed. On 2026-12-23 gpc21's /tmp held 84,000 of them, 62,000 of agent1's, and had 80 % of its inodes used: at
100 % every program that writes there fails, for every user. A process id that comes round again meets a folder of the
other user's, which it cannot empty or write: `machine::tests::each_kind_of_power_reads_as_the_stamp_says` failed a
suite run on task/tiers-gates that way (PermissionDenied at machine.rs:327).

### Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

### Notes
- The sites are the uses of `std::env::temp_dir()` in tools/harness (src and tests), and tools/assets/src/cache.rs.
- One helper that makes a folder nobody else has and removes it when the test ends would close both.
- The folders already there still have to be cleared, each user's own.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
