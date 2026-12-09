---
created: 2026-12-09
priority: '2'
---

# B-Z2G566HU4QPTEJET The drive runs prune-builds after each merge

## Why
prune-builds only lists and removes when run. The drive removes worktrees after each merge, so running it there keeps rob1's disk from filling (twice by hand on 2026-12-09, 24G and more).

## Notes
From task/prune-builds. AGENTS.md's Drive gains a line: the drive runs mise run prune-builds after each merge's worktree removal and reports the unknown folders with their sizes. Whether the drive passes --remove itself, unattended, is the owner's call: drive-calls/2026-12-09-prune-builds.ask.json.
- owner (drive-calls/2026-12-09-prune-builds): yes, with --remove, unattended; AGENTS.md's Drive integrate line now says so
