---
date: 2026-12-04
read_if:
  - you count allocations under ASan
refs:
  - client/src/ui_test_main.c
---

# L-BFX37SMCV4W34GRO gcc's libasan exports its malloc and free hooks but ships no header for them

## Observation
gcc's libasan exports `__sanitizer_install_malloc_and_free_hooks`, but gcc ships no header declaring it, so the UI test declares it itself.

## Why it matters
The hook is how the UI test proves nothing is allocated after start without wrapping the allocator; the missing header makes it look unavailable under gcc.
