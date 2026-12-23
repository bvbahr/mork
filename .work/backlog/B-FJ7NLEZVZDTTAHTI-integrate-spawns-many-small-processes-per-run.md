---
created: 2026-12-17
---

# B-FJ7NLEZVZDTTAHTI integrate spawns many small processes per run

## Why
TODO: the need or problem, and who has it.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
integrate's step in the suite is 17 s of a suite then at 150 of 151 s. A full integrate run costs about 0.3 s, mostly many small harness and git spawns; `harness integrate tree` alone runs six times per run in `assert_checkout` (scripts/integrate.sh). Cutting the spawns is the step's real saving (integrate-ancestry's coder, 2026-12-17).
