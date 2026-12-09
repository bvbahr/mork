---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - agent
created: 2026-12-09
success_criteria:
  - '`mise run prune-builds` lists, without removing anything, every hash-named folder under MORK_BUILD that no worktree of any clone building there names, with its size and the checkout it recorded; `--remove` removes exactly those'
  - The clones are found from what the checkouts record under MORK_BUILD as they run, never from paths written in a file of the repo
  - A folder whose name is not a checkout key (third-party, reference, cargo and the like) and a folder a running process uses are never listed or removed
  - The rule naming a checkout's folder is one function of env.sh, which the build and the prune both call, and a test pins mise.toml's MORK_OUT to it
  - A test in the suite proves each of the above on a throwaway MORK_BUILD with fake clones, and CI passes on the branch
  - A dry run against the real MORK_BUILD on the build host is recorded as evidence
---

# task/prune-builds

## Purpose
Removing a worktree leaves its build output behind under MORK_BUILD; nothing pruned them, and on 2026-12-09 they filled
the build host. One task lists those outputs and, asked to, removes them.

## Scope
In: a mise task and its script; each checkout recording its path in its own folder; env.sh's checkout key as one
function; a script test in the suite.
Out: pruning inside the third-party store (B-TTBUOXWQ435L7A4S's other parts); running the prune on a schedule.

## Context & constraints
- Several clones share MORK_BUILD (mork and mork2 on rob1); a clone is known only by a checkout of it having recorded
  itself, so no host path is written in the repo.
- A folder is a checkout's when its name is twelve hex digits (env.sh's checkout key); every other folder is
  someone else's and stays.
- Default dry run; a folder in use by a process (cwd, executable, open file or mapping) is kept whatever the lists say.

### Origin
Promoted from backlog: B-DFUUNZESXUD6OKLB Build outputs of removed checkouts are pruned, not left to fill the build host

### Why
Each checkout builds into its own folder under MORK_BUILD, named by a hash of its path (scripts/env.sh), 0.5 to 6 GB each. Removing a worktree leaves that folder, and on 2026-12-09 87 GB of them filled rob1's root: commits and merges failed with "out of diskspace" until the lead removed the outputs of deleted checkouts by hand (24 GB).

### Notes
- A checkout's output is dead when no clone's `git worktree list` names its path and the folder is not one a caller named (deploy's reference, third-party). A mise task (e.g. `mise run prune-builds`) could list and remove those; the drive's census would run it.
- Several clones share MORK_BUILD (mork and mork2), so the check must read every clone's worktree list, not one.


## Next
Write checkout_key and the record in env.sh, scripts/prune-builds.sh with its mise task and test; push and dispatch CI

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
