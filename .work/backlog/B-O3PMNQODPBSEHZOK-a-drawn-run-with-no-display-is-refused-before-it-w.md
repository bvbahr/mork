---
created: 2026-12-09
priority: '3'
---

# B-O3PMNQODPBSEHZOK A drawn run with no display is refused before it waits or starts anything, bundled or not

## Why
display_needed is the one check every drawn run makes first (env.sh, D-NBONQOCRU2UWE2FN), but bundle-run.sh waits for a quiet target before the run's script makes it, so a run with no display can end void, to be run again, where it should be refused (exit 2); and pitch.sh never makes it, so pitch draws in software unasked where doll-close and doll-grounded are refused.

## Notes
- From overarching review 18. After task/measure-gate (same lines of bundle-run.sh).
- pitch.sh calls `display_needed pitch` before it starts its server.
- bundle-run.sh refuses before budget_run_tell and budget_run_wait. It needs every run that draws, evidence included: `drawn` can hold them all, since budget_run_measures asks `measurements` first. It sources budget.sh only, so display_needed must be reachable there.
- scripts/measure-test.sh: a bundled frame and shot with a lock and no display exit 2 without waiting; pitch with neither option exits 2 and starts no server.
- env.sh's display_needed comment says "the evidence a frame run draws"; pitch is not a frame run, so reword it.
- pitch.sh keeps no stamp, so it never reaches budget_run_verdict and the harness's renderer check (tools/harness/src/verdict.rs#run_verdict): on a MORK_DISPLAY whose GL is a software renderer it passes where doll-close is refused (task/renderer-check). When pitch gains display_needed, it also reaches the renderer check, through the gate rather than by a call of its own.
- scripts/walkers.sh has the same gap (task/locomotion, U-HHY4JEQIQJ7DFSUV).
