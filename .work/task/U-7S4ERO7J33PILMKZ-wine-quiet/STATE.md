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
Done in execute: awaiting the lead's review and merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1 (a494bfe1): scripts/env.sh holds wine_runner, variant_runner and wine_path; `rg -n -w 'wine|winepath' scripts` finds wine run only in env.sh's wine_runner and wine_path (the rest are comments); client-test.sh, unit-test.sh and ui-test.sh take their runner from variant_runner, the APPDATA scenario runs wine_runner and wine_path; shellcheck -x clean on the four scripts.
- Criterion 2 (a494bfe1): client-test.sh's grep -vE of '^[0-9a-f]+:(fixme|err|warn|trace):' is gone; the another-digest check compares the whole log, which on rob1 is the one line "the core's header carries a different digest from this program's (result 8)". Negative control: the same binary under bare wine prints Debian's four-line wine32 hint before that line, which the check would fail.
- Criterion 3 (rob1, wine64 without wine32, windows build of a494bfe1 under flock -s rob1.lock): MORK_WINE=1 unit-test.sh windows 'unit-test: 4 checks, 0 failed' (1 s); ui-test.sh windows 'ui-test: 492 checks, 0 failed, 23 cases' (1 s); client-test.sh windows all eight ok lines, APPDATA included (8 s); rg finds no wine32, :fixme: or :err: in run/client-windows, unit-test-windows.log or ui-test-windows.log.
- Criterion 4: CI run 48244660951 on a494bfe1 green, linux (check with shellcheck, test) and windows (cross-build).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: Debian's wine wrapper (/usr/bin/wine, and winepath, which execs it) prints a wine32 hint on stderr unless WINEDEBUG starts with -all or holds err-all, and sets WINEDEBUG=fixme-all when it is empty; scripts run Windows binaries through env.sh's wine_runner, which sets -all (scripts/env.sh)
- [ ] process: the brief said CI's windows job runs these runners under wine; it only cross-builds (ci.yml), so the wine runs are proved only on a host with MORK_WINE=1 (B-62X67LUUJ2HQHUJN tracks real Windows in CI)
- [ ] learning: perf: on rob1 the MORK_WINE windows runners take 1 s (unit-test), 1 s (ui-test) and 8 s (client-test), wall time of one run each, not measured against a baseline

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 env.sh holds wine_runner, variant_runner and wine_path; the three runners use them; the fixme filter is gone
