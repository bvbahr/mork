---
phase: finalize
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
The harness's tests clean up after themselves, so that runs neither fill the shared temp folder nor fail on another
user's leftovers. It unblocks slice/tiers, whose suite run failed that way.

## Scope
In: the temp folders of the tests in tools/harness and tools/assets.
Out: the server's and core's tests, the harness's run folders outside tests, and the folders already left behind.

## Context & constraints
The code is on branch task/test-folders, from main.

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
Merged as 45a9ab36; to be closed.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Built in ffc629f3: check and analysis pass, and the suite on its second run (2205 passed, 22 skipped, gpc21; /scratch/agent2/mork/test-folders). The run before it stopped as void, other processes having used the build host's CPU. The folder the coder seems to have given a run as its temp folder (U-V2BBG5SVX445GQSD-tmp there) is empty after it; the review checks that this is what it shows.
- Reviewed: one finding, medium, that the supervise tests' shell lines did not quote the temp folder's path; fixed in c0b2e0ca.
- Criterion 1, seen with a temp folder made empty for each run: the tests of tools/harness and tools/assets at 07581500 (main merged in; 317 of 318 passed, the one failure for want of this worktree's compiled content) left 0 entries; mork-harness at c0b2e0ca, with a space in the folder's path, 302 of 302 and 0 left; a test broken on purpose to panic with its folder made, 0 left.
- Criterion 2: a folder's name is drawn from the system's randomness, and one that is there already is passed by, never taken over (test-support/src/scratch.rs).
- Criterion 3: check, analysis and the suite pass on c4138fa0 with main merged in (2205 passed, 22 skipped), whose tree is 45a9ab36's but for the project log; main's CI is green on 45a9ab36 (51443411693).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
