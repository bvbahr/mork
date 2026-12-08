---
created: 2026-12-04
---

# B-Z5FCBVQGAJHCDH3T Release builds carry test switches and a linker warning

## Why
MORK_PLAIN_UDP, a switch for wine's missing socket options, ships in the client core, and the Windows link prints an auto-image-base warning. A release build should carry neither.

## Notes
Make test switches compile-time or test-only, as the UI spike did for its unguarded-library switch; clean the linker flags when the toolchain allows.
- identity: hello_as_version is a trust-everything client in the core's public API (it can go behind the test-peers feature), and --ui-clicks ships in client-window; compiling it out needs a separate test build of the windowed client.
