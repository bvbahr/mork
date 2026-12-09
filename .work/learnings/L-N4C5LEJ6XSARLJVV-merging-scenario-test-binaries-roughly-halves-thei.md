---
date: 2026-12-08
read_if:
  - you add a server scenario test or a test binary
refs:
  - server/tests/scenarios/main.rs
---

# L-N4C5LEJ6XSARLJVV Merging scenario test binaries roughly halves their time

## Observation
Merging the server's scenario tests into one test binary roughly halved their time in the suite, as each binary was built, linked and started on its own.

## Why it matters
A new scenario joins the shared binary unless it needs one of its own (a counting allocator, or a run optimised on the reference machine), which its file says.
