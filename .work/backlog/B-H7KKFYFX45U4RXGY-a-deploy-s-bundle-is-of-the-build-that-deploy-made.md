---
created: 2026-12-09
priority: '3'
---

# B-H7KKFYFX45U4RXGY A deploy's bundle is of the build that deploy made

## Why
deploy.sh builds, then bundles, in two calls that each take build_lock; bundle.sh takes no expected identity, and `harness stamp built` (identity.rs `built`) checks only that the build's identity files agree with each other. Every build between the two is refused, except a complete `build.sh linux --bundle` (deploy's own), so a second deploy of the same checkout that rebuilds moved code between the calls ships the second build: truthfully named, but not the build the first deploy made (overarching review 19).

## Notes
- Fix: bundle.sh takes the identity deploy sampled after its build and refuses another. Holding the lock across both calls is the weaker option, as build.sh and bundle.sh each take it.
- Reword with the fix: D-PWALBU6IOERJVPIA ("a build between deploy's build and its bundle is refused by `harness stamp built`") and scripts/env.sh's build_lock comment, which hold for every build but a complete `linux --bundle`.
