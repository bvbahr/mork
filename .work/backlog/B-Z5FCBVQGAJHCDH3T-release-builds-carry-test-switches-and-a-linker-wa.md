---
created: 2026-12-04
---

# B-Z5FCBVQGAJHCDH3T Release builds carry test switches and a linker warning

## Why
MORK_PLAIN_UDP, a switch for wine's missing socket options, ships in the client core, and the Windows link prints an auto-image-base warning. A release build should carry neither.

## Notes
Make test switches compile-time or test-only, as for the UI spike's MORK_UI_TEST_UNGUARDED_LIBRARY (B-OTZWME4ZA6AUNRJY); clean the linker flags when the toolchain allows.
