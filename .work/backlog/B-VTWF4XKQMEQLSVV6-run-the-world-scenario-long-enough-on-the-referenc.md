---
created: 2026-12-04
---

# B-VTWF4XKQMEQLSVV6 Run the world scenario long enough on the reference machine for percentiles to mean something

## Why
A world scenario runs 100 to 200 ticks, so its p99 is its maximum, and the 8 ms tick budget (D-CBCY4M2MH23FPM7A) is judged on one outlier.

## Notes
perf. Each world scenario runs 100 to 200 ticks, so its p99 is its maximum: honest, but not a figure a budget can rest on. A longer stamped deploy run (minutes, several clients moving) gives tick and generation work distributions worth quoting.
