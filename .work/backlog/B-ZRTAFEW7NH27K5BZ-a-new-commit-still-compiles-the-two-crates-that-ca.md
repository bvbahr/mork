---
created: 2026-12-29
---

# B-ZRTAFEW7NH27K5BZ A new commit still compiles the two crates that carry the build's id

## Why
Since task/commit-rebuild a new commit no longer compiles `mork-core`, but `mork-capi` and `mork-server`, which carry the build's id, are still compiled and linked again. On gpc21 at load 27 to 74 a commit of records alone still takes 19 s of "build linux", against 7 s with nothing changed. The id is a string: a small C file compiled at link time could hand it over as a symbol, as the client's own `#BUILD` stamp is, so that a new commit links and compiles nothing in Rust.

Two smaller things the same task left: under zig the C half saves wall time but no CPU, as zig's own cache already kept those objects (0.5 to 1.7 s of CPU dearer a build), and the flat `obj/*.o` of builds before it lie unused in every older build folder until that folder is pruned.

## Done-when
- A commit that touches no source compiles no Rust crate in "build linux" and "build asan", and both ends still announce the build they are (D-SD7M4DRPYS7VCG7N)
- A build that nobody stamped still says "dev"
- The time before and after is measured on the measuring host

## Notes
TODO
