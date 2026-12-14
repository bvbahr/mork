---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you announce, log or compare a build
  - you change how a build is named or stamped
refs:
  - core/build.rs
  - tools/harness/src/identity.rs
  - scripts/build.sh
  - core/src/identity/build_id.rs#BUILD_ID
---

# D-SD7M4DRPYS7VCG7N A build id is told, never judged: the stamp name, set by the build scripts

## Context
The handshake announces what each end is. Two builds can differ in commit and still agree on every identity that decides play: protocol, worldgen and content.

## Decision
A build id names the checkout a stamped build came from, marked when the tree differs from its commit: it is the name in the identity the build records beside its binaries (D-APOFYGVUKEGASUON), worked out in one place, the stamp. Builds the scripts do not stamp say "dev". It is announced, logged by both ends and kept in diagnostics, and never declines a join.

## Why
Declining on the commit would split players over changes that cannot affect play, while a decline on an identity names a real incompatibility. Stamping only in the build scripts keeps an edit from recompiling the core under check and test.

## Consequences
A report of a fault names the build; a "dev" build is one nobody stamped.
The wire's identity is a digest of the source that lays it out (D-4Y4EBIKXBMFBDA77), so an edit to those files, a comment or a test included, declines a join too: "changes that cannot affect play" excludes them.
