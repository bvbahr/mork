---
created: 2026-12-11
---

# B-TBPFMP6Q5XTFABRT Prune dead worktrees' builds between merges, not only at integrate

## Why
/scratch on the build host filled (243 MB free) during task/terrain-spike and a deploy failed writing its bundle; `mise run prune-builds --remove` freed 70 GB of builds whose checkouts were gone. The prune runs only at integrate, so a run of dead worktrees fills the disk between merges.

## Notes
process. Candidates: the drive's census prunes too, or a deploy prunes before it builds when the disk is short.
