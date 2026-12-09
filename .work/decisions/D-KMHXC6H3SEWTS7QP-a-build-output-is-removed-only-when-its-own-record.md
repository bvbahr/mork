---
status: accepted
date: 2026-12-09
read_if:
  - you change what prune-builds removes, or what env.sh records
refs:
  - scripts/prune-builds.sh#lookup
  - scripts/prune-builds.sh
  - scripts/env.sh#checkout_key
---

# D-KMHXC6H3SEWTS7QP A build output is removed only when its own record proves its checkout gone

## Context
Build outputs live under MORK_BUILD, one folder per checkout path, and checkouts come and go: worktrees of several clones share the build root, and a removed checkout leaves its folder behind (24G and more on rob1 in one day).

## Decision
- A build output is removed only when its own record proves its checkout gone: the record's path keys the folder, and that path is absent. Absent means the nearest existing ancestor of the path is a folder that can be searched, or a file; behind a folder that cannot be searched or a link that leads nowhere, for a path that is not absolute, and whenever the lookup itself fails, the path is unknown. The judgement is made in one place, prune-builds.sh's lookup, when the folder is listed and again before it is removed.
- Anything else is listed as unknown, with its size, and kept.

## Why
The clones sharing MORK_BUILD cannot be enumerated, so no worktree list proves a folder dead: a folder missing from one clone's worktree list may belong to another clone. Rejected: removing what no worktree list names (removes a live clone's build), and an age limit (removes a checkout merely idle).

## Consequences
- Folders written before the record existed show as unknown until their checkout builds again or someone removes them by hand.
- A checkout on a filesystem that is not mounted still reads as gone: a stated limit, as nothing tells it from a removed one; the build host mounts none.
