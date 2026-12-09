---
created: 2026-12-09
priority: '3'
---

# B-6LPXADBCL3XNCFBZ fixtures.sh compiles the content it needs, as it unpacks the assets

## Why
fixtures.sh, run alone on a new build folder, stops on the uncompiled base set ("content.sh compiles it"); with --key it compiles the set itself, so a make could too, by the same rule a build makes its own inputs (D-6APLHSJFZUOZ2F3A).

## Notes
- From task/unpack-once.
