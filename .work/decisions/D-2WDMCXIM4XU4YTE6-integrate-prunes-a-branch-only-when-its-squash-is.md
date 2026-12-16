---
status: accepted
date: 2026-12-16
read_if:
  - you change how integrate prunes branches or worktrees
  - integrate kept a branch after a merge
refs:
  - scripts/integrate.sh#prune_branch
---

# D-2WDMCXIM4XU4YTE6 integrate prunes a branch only when its squash is proved by tree

## Context
After a squash merge the lead removes the task branch, its worktree and its remote branch. A squash leaves no ancestry, so whether the branch's work is on main has to be shown another way.

## Decision
`mise run integrate` prunes a branch only when merging the branch tip into the parent of the squash commit gives exactly the squash commit's tree. Otherwise it keeps the branch, says why, and still exits 0.

## Why
A branch that is deleted while its work is not on main cannot be recovered from the repo. A tree match is a proof that needs no judgment. A squash whose conflicts the lead resolved, or that the lead edited, fails the proof even when nothing was lost. The lead then checks it and removes the branch by hand. Asking the lead to remove a branch now and then costs little. A command that guesses can destroy work.

## Consequences
Every squash the lead resolved by hand leaves its branch and worktree for the lead to remove. The first case was review 59's records merge a9a45785, whose project-log line conflicted.
