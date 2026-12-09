---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - scripts/env.sh holds the one wine runner (WINEDEBUG=-all, plain UDP), and client-test.sh, unit-test.sh and ui-test.sh run every Windows binary and winepath through it; rg finds no other wine invocation in scripts/
  - client-test.sh's filter of wine's diagnostic lines is gone, and its another-digest check compares the client's whole output
  - '`MORK_WINE=1` client-test.sh, unit-test.sh and ui-test.sh windows pass on rob1, which has wine64 and no wine32, with no wine32 hint in their logs'
  - CI green on the branch
---

# task/wine-quiet

## Purpose
The Windows runs under wine pass on a host without wine32: wine is run one way, quiet, so its own diagnostics and Debian's wine32 hint never mix with what the client says.

## Scope
In: scripts/env.sh's wine runner; client-test.sh, unit-test.sh, ui-test.sh using it; the fixme filter's removal.
Out: scripts/bundle.sh, build.sh (task/bundle-runs) and frames.sh (task/evidence-runs); the CI workflow, whose windows job only cross-builds and runs nothing under wine.

## Context & constraints
Debian's /usr/bin/wine (wine-stable, which winepath also execs) prints the wine32 hint on stderr unless WINEDEBUG starts with -all or holds err-all, and sets WINEDEBUG=fixme-all when it is empty. Wine lacks the socket options quinn's default UDP layer insists on (core/src/net/socket.rs), so everything under wine runs with MORK_PLAIN_UDP. No test reads a wine debug channel: they read the binaries' own lines, exit statuses and the crash log.

### Origin
Promoted from backlog: B-OORHT2TJGYN26WCV client-test.sh's windows run passes on a host without wine32

### Why
Debian's /usr/bin/wine prints a wine32 hint on stderr unless WINEDEBUG holds -all, which fails client-test.sh's check that another digest's client says one line only, so `MORK_WINE=1 scripts/test.sh` fails on a host without wine32 (task/player-folder).

### Notes
- Put WINEDEBUG=-all in the runner (scripts/client-test.sh:22, and ui-test.sh's and unit-test.sh's), after which the fixme filter can go.


## Next
Run the three runners windows under MORK_WINE on rob1 (wine64, no wine32); push and dispatch CI.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 env.sh holds wine_runner, variant_runner and wine_path; the three runners use them; the fixme filter is gone
