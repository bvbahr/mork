---
created: 2026-12-28
---

# B-PIJ6X2Z6L6PWOMCR Nothing lints the server as players get it, without test hooks

## Why
The check lints the server with its test hooks on. The build that players get has them off, and two warnings and one lint of that build stood unnoticed on the new ground's branch (`server/src/sim/reduced.rs`, `server/src/sim/reduced/far.rs`) until a coder happened to build it. All are mended (c6615dc4d); nothing keeps the next one out.

`cargo clippy -p mork-server -- -D warnings` costs about 2 s warm and 7 s after a change of the core on the build host, and the check has used 44 to 47 of its 60 s there.

## Done-when
- A warning or lint of the server built without test hooks fails the check, the analysis or CI, whichever its cost fits

## Notes
TODO
