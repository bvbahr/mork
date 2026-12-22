---
created: 2026-12-23
---

# B-2WB5M7YMH24S2RXN content.sh run without mise in a worktree writes into the main checkout's build folder

## Why
Nothing else tells scripts/content.sh the worktree's own folder, so it silently overwrites the build of another checkout. It should refuse, or find its own.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
TODO
