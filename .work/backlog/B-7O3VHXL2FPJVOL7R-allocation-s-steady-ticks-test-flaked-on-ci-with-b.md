---
created: 2026-12-09
priority: '2'
---

# B-7O3VHXL2FPJVOL7R allocation's steady_ticks test flaked on CI with builds ignored

## Why
server/tests/allocation.rs:241 failed on CI 48170350947 (task/naming-calls-2, no behaviour change) with "4 breaks and 0 placings applied, 3 builds ignored"; it passes on main 7a9e076. A flaky test teaches readers to rerun instead of reading the failure.

## Notes
- Likely the scripted client's builds racing its hold, not a visit (that client has none). From task/keys-stop (U-2R7UII7LT5VR4EKM).
