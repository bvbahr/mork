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
The host's mise config sets MORK_BUILD and overrides one exported in the shell, so a clean-clone test needs a clone-local mise.local.toml, and `mise exec -- env MORK_BUILD=…` is the way to point one run elsewhere. Scripts run outside mise lack its environment and fall back to another build key, so they read a different folder from the one mise built into.

## Why it matters
Both look like a passing or failing run of the code under test while reading someone else's binaries; reviewers twice built into the shared folder before per-checkout keys.
