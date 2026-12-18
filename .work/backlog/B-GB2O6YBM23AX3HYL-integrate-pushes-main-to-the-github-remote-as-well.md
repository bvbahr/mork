---
created: 2026-12-18
---

# B-GB2O6YBM23AX3HYL integrate pushes main to the github remote as well as origin

## Why
Gitea does not mirror to GitHub (owner, 2026-12-18), and CI runs on GitHub's bvbahr/mork. `scripts/integrate.sh` pushes main to origin only (around line 196) and then polls for main's CI run. That run starts only after a lead pushes main to the `github` remote by hand. If the lead forgets, integrate waits for a run that never comes.

## Done-when
- `mise run integrate` pushes the merge commit to the `github` remote as well as to origin before it polls for the run, under the same refusals as its origin push.
- `scripts/integrate-test.sh` covers the second push, and a failed push to `github` stops integrate with a message that names the remote.
- AGENTS.md's integrate bullet says integrate pushes to both remotes.

## Notes
TODO
