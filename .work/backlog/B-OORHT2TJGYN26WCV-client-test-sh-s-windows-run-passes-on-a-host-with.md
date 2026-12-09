---
created: 2026-12-09
priority: '3'
---

# B-OORHT2TJGYN26WCV client-test.sh's windows run passes on a host without wine32

## Why
Debian's /usr/bin/wine prints a wine32 hint on stderr unless WINEDEBUG holds -all, which fails client-test.sh's check that another digest's client says one line only, so `MORK_WINE=1 scripts/test.sh` fails on a host without wine32 (task/player-folder).

## Notes
- Put WINEDEBUG=-all in the runner (scripts/client-test.sh:22, and ui-test.sh's and unit-test.sh's), after which the fixme filter can go.
