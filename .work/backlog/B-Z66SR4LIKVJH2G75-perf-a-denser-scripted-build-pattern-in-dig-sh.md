---
created: 2026-12-07
---

# B-Z66SR4LIKVJH2G75 (perf) A denser scripted build pattern in dig.sh

## Why
dig.sh's load is light; a denser pattern would stress remesh and upload.

## Notes
perf. scripts/dig.sh breaks every 6 ticks and places every 10, some eight builds a second at one spot. A pattern that edits many chunks a second, as a group digging would, stresses remesh, relight and upload; measure it against D-CBCY4M2MH23FPM7A's frame on the reference machine.
