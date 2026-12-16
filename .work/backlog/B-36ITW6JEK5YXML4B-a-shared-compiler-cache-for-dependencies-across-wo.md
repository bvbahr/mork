---
created: 2026-12-16
---

# B-36ITW6JEK5YXML4B A shared compiler cache for dependencies across worktrees

## Why
Every new worktree builds its dependencies cold, about the first 23 s of a cold test build on the build host
(L-FBDGKHULZJHTMU7T). sccache as tried in task/build-speed hit nothing, as each checkout's target folder has its own
path. Worth it only if new worktrees' cold builds come to matter; mork-core, not the dependencies, decides the time.

## Done-when
- A second worktree's cold build hits a shared cache for its dependencies, measured with cargo --timings

## Notes
Perf work: build time.
