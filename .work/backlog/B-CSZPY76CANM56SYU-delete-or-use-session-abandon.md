---
created: 2026-12-08
---

# B-CSZPY76CANM56SYU Delete or use Session::abandon

## Why
core/src/net/server.rs has a documented Session::abandon that nothing calls. Dead code with a doc reads as a path the server takes when a session never got going.

## Notes
From the overarching review of 2026-12-08 (part 4). Delete it, or call it where its doc says it belongs.
