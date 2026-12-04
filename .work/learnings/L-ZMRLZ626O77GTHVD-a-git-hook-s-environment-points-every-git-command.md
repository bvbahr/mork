---
date: 2026-12-04
read_if:
  - a script run from a git hook or check runs git on another repository
refs:
  - scripts/deps.sh
---

# L-ZMRLZ626O77GTHVD A git hook's environment points every git command it runs at the repository being committed

## Observation
The pre-commit hook runs the check, which fetched the client's C dependencies. Git exports GIT_DIR to its hooks, and `git -C <dir> init` and `fetch` obey GIT_DIR over the directory: a first fetch in a fresh worktree initialised mork's shared repository as bare and fetched sokol into it shallow. Every checkout and worktree then refused git commands with "must be run in a work tree".

## Why it matters
Anything the check or a hook runs that touches another repository must clear the git environment first; the damage lands in the shared config, so one worktree's commit breaks every other.
