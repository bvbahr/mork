---
date: 2026-12-04
read_if:
  - a build or test reads the wrong MORK_BUILD folder
  - you run a script outside mise exec
refs:
  - scripts/env.sh
---

# L-VZFRS2LFXK5QTIMU Under mise, the host's config decides the build folder, not the shell

## Observation
The host's mise config sets MORK_BUILD and overrides one exported in the shell, so a clean-clone test needs a clone-local mise.local.toml, and `mise exec -- env MORK_BUILD=…` is the way to point one run elsewhere. Scripts run outside mise lack its environment: env.sh keys the checkout's folder as mise does (checkout_key), but without the host's MORK_BUILD it looks under the checkout's own build/, a different folder from the one mise built into; env.sh sourced from `sh -c` finds the checkout from `$0`, which is then the shell, so it hashes another path and derives another folder still. mise also loads every parent folder's mise.toml, so a worktree nested in a checkout inherits that checkout's resolved environment: a per-checkout value that reads itself back (`env.X | default(…)`) takes the parent's, and agent worktrees built into main's folder until MORK_OUT was derived from config_root alone. MORK_OUT reads MORK_BUILD when mise.toml is loaded, so a MORK_BUILD reaches it only from a config loaded before that, the global one (`~/.config/mise/conf.d/`): set in the checkout's mise.local.toml, it moves the third-party store but leaves MORK_OUT under the checkout's build/ (the measuring host's setup, task/suite-stamp).

## Why it matters
Each looks like a passing or failing run of the code under test while reading someone else's binaries: main's suite failed on a test binary another worktree had built.
