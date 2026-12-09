---
created: 2026-12-09
priority: '2'
---

# B-CO3G5EVODVMMYTOJ A bundle's client-test run ships the client-other-digest it runs

## Why
bundle-run.sh offers the `client-test` run, but bundle.sh does not ship `client-other-digest`, which client-test.sh runs, so the run fails on the target with status 127 (deploy build-provenance client-test at 1cc2880e). A bundle offers only runs it can make: ship the binary or drop the run from the bundle's list.

## Notes
TODO
