---
created: 2026-12-23
---

# B-XDFR7LDLNC2D47R5 The commit hook does not type check the UI, so the suite is first to see a Luau type error

## Why
A type error in the UI passes the commit and fails minutes later in the suite, or in CI.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- From task/largest-view. The check has 60 s in all, so the type check has to fit what is left of it.
