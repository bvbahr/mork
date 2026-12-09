---
created: 2026-12-09
priority: '1'
---

# B-5SCMLIFP22EKLQDG Check the C API digest before the first layout-dependent call

## Why
A mismatched client and library must fail closed (PILLARS, D-MCHY5XMDLE43RFHO), but the digest is first compared at mork_core_footprint, after settings_load (client/src/launch.c) has already had the library write a MorkSettings laid out by the library's header into storage sized by the client's. Both clients load settings first (headless_main.c, window_main.c).

## Notes
- Overarching review 8, finding 1.
- Give the C API a digest check that takes no header-defined struct (a scalar), called before the first layout-dependent call; both clients call it first, and a test shows a mismatch stops startup before anything is written.
- Same pass: scripts/header.sh's generated comment says a client built against another header gets DigestMismatch; make it 'a client whose header carries a different digest' (review 8, finding 2).
