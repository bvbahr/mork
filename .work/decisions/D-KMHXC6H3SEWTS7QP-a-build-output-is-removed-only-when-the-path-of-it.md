---
status: accepted
importance: structural
date: 2026-12-09
read_if:
  - you change what prune-builds removes, or what env.sh records
refs:
  - scripts/prune-builds.sh#lookup
  - scripts/prune-builds.sh#built_from
  - scripts/prune-builds.sh
  - scripts/env.sh#checkout_key
---

# D-KMHXC6H3SEWTS7QP A build output is removed only when the path of its key that it names, by record or by build, is proved absent

## Context
Build outputs live under MORK_BUILD, one folder per checkout path, and checkouts come and go: worktrees of several clones share the build root, and a removed checkout leaves its folder behind (24G and more on the build host then, in one day).

## Decision
- A build output is removed only when the path it names proves its checkout gone: the path keys the folder, and that path is absent. The path named is its record's, or for a folder with no record (made by a bare cargo command) the one among the paths its build names and their ancestors (cargo's dep-info and library metadata, built_from) whose key is the folder's name; the key match, not where the candidates come from, is the proof. Absent is proved, never inferred from a test that failed: the nearest ancestor of the path that a lookup finds is a regular file, or a folder whose listing can be read and does not name the next component toward the path. Behind a folder that cannot be listed or a link that leads nowhere, under a name a listing has but no lookup finds, for a path that is not absolute, and whenever the lookup itself fails, the path is unknown. The judgement is made in one place, prune-builds.sh's lookup, when the folder is listed and again before it is removed.
- A folder whose checkout is there is live, and is not listed. Any other that is not proved dead (no record and no path of its key in its build, a record naming a path of another key, something at the path that is no checkout, a path that cannot be looked up) is listed as unknown, with its size, and kept. A dead folder that a running process uses is listed as in use and kept; under --remove, so is one whose checkout came back, or can no longer be looked up, when it is judged again.

## Why
The clones sharing MORK_BUILD cannot be enumerated, so no worktree list proves a folder dead: a folder missing from one clone's worktree list may belong to another clone. Rejected: removing what no worktree list names (removes a live clone's build), and an age limit (removes a checkout merely idle).

## Consequences
- A folder with no record whose build names no path of its key (a bare `cargo test -p` of a crate with no workspace dependency names it only in debug info, which is not read) shows as unknown until its checkout builds through a script or someone removes it by hand.
- A checkout on a filesystem that is not mounted still reads as gone: a stated limit, as nothing tells it from a removed one; the build host mounts none.
- A listing on a filesystem that folds case or normalizes names may spell a name otherwise than the record, which then reads as absent: a stated limit, as the build host has none.
