---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you change how a build records what it built
  - a stamp says the checkout moved or refuses mismatched builds
refs:
  - tools/harness/src/stamp.rs
  - tools/harness/src/identity.rs
  - scripts/build.sh
  - scripts/bundle.sh
---

# D-APOFYGVUKEGASUON A measurement names the build that ran, and both halves of it must agree

## Context
The client and server binaries come from separate builds that share cargo's output, and agents keep editing a checkout after building in it, so the checkout at run time is often not what ran.

## Decision
Each build records its identity beside the client and beside the server it produced, and a measurement is refused unless the two agree. For a run in a checkout, one that moved since the build is recorded in the stamp, not refused. A bundle is refused when the checkout it takes its run scripts and content from is not the code the build recorded, checked before and after it takes them: a bundle carries no checkout, so a moved one could be neither recorded nor told by its runs.

## Why
The stamp must describe the binaries, not the tree around them: an identity read from git at run time named the wrong code whenever the checkout moved, and a server rebuilt by another variant ran under a client's identity. Refusing a run for a moved checkout would block every run after an unrelated edit without making any number more honest, since the identity already names what ran.

## Consequences
A stale or mixed build fails loudly and asks for a rebuild. Supports D-RD4M4XKIL3AKTVZI.
