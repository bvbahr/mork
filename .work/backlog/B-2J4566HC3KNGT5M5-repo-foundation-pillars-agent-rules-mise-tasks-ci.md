---
created: 2026-12-04
---

# B-2J4566HC3KNGT5M5 Repo foundation: pillars, agent rules, mise tasks, CI, scratch build dirs

## Why
TODO: the need or problem, and who has it.

## Notes
Opens shared-world, after founding-spikes settles the toolchains. Port skelly's PILLARS in spirit, rewriting the static-analysis pillar for C and Rust. Add AGENTS.md, mise tasks (setup, build, run, test, shot, bench, check), a pre-commit check with a time budget, a CI run bound of about twice the measured time, and build output under /scratch/$USER/mork per checkout. Pin skelly-assets the ahg3/rog1 way: tag plus manifest sha plus per-pack sha, a cache keyed by digest, and a test that the pin equals what content names.
