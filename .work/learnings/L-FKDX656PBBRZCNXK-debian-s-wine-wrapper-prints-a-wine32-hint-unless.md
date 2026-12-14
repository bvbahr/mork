---
date: 2026-12-09
read_if:
  - you run a Windows binary under wine, or read a wine run's log
refs:
  - scripts/env.sh
  - tools/harness/src/layout.rs
---

# L-FKDX656PBBRZCNXK Debian's wine wrapper prints a wine32 hint unless WINEDEBUG silences it

## Observation
Debian's wine wrapper (/usr/bin/wine, which winepath also execs) prints a wine32 hint on stderr when only wine64 is installed, unless WINEDEBUG starts with -all, holds ,-all or holds err-all; it sets WINEDEBUG=fixme-all when empty.

## Why it matters
No setting silences the hint and keeps wine's err: lines, so a failing wine run's log holds only the binary's words; re-run it by hand without the runner to see wine's own. Scripts run Windows binaries through env.sh's wine_runner and the harness through layout.rs's WINE_ENV, both setting -all.
