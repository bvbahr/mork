---
created: 2026-12-09
priority: '2'
---

# B-DFUUNZESXUD6OKLB Build outputs of removed checkouts are pruned, not left to fill the build host

## Why
Each checkout builds into its own folder under MORK_BUILD, named by a hash of its path (scripts/env.sh), 0.5 to 6 GB each. Removing a worktree leaves that folder, and on 2026-12-09 87 GB of them filled rob1's root: commits and merges failed with "out of diskspace" until the lead removed the outputs of deleted checkouts by hand (24 GB).

## Notes
- A checkout's output is dead when no clone's `git worktree list` names its path and the folder is not one a caller named (deploy's reference, third-party). A mise task (e.g. `mise run prune-builds`) could list and remove those; the drive's census would run it.
- Several clones share MORK_BUILD (mork and mork2), so the check must read every clone's worktree list, not one.
