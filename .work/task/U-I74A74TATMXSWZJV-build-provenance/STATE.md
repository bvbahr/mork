---
phase: execute
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'a build announces the identity it recorded: build.sh samples the identity once, and no reader of the identity turns its failure into success'
  - stamp.sh reads the checkout's own index, with git's variables unset as deps.sh does
  - a bundle refuses when the checkout's identity differs from the build's recorded one, checked before and after collecting content and run scripts
  - 'stamp-test.sh covers each: a failed identity through every command, an inherited GIT_INDEX_FILE, an edit between build and bundle'
  - CI green
---

# task/build-provenance

## Purpose
A build and its bundle name the code they were made from, and nothing else: the build announces the identity it recorded, the identity reads the checkout's own index, and a bundle refuses a checkout that moved since the build.

## Scope
In: scripts/build.sh (MORK_BUILD_ID from the one identity it samples), scripts/stamp.sh (identity under git's variables unset; no reader that turns a failed identity into success), core/build.rs's comment, scripts/bundle.sh (refuses a checkout whose identity differs from the recorded one, before and after collecting), scripts/stamp-test.sh, D-APOFYGVUKEGASUON's harvest sentence.
Out: the shared-lock helper around scripts/deploy.sh's locking lines, budget.sh and test.sh (task/quiet-before-lock).

Folded in from B-IOGYWWEW6LCSOPLY (A bundle's scripts and content come from the tree its provenance names):
- Why: scripts/bundle.sh checks only that the three binaries' identities agree, then compiles content and copies run scripts from the checkout as it is when bundling, checked against nothing. An edit between build and bundle runs under the old name, though bundle.sh and deploy.sh say the bundle names the code the build recorded, and D-RD4M4XKIL3AKTVZI makes a result without the code it measured not a measurement. A bundle's stamp says `checkout none`, so a moved checkout is neither recorded nor refused (D-APOFYGVUKEGASUON covers runs in a checkout only).
- Notes: Overarching review 12, finding 3 (Fable-verified). bundle.sh refuses when `stamp.sh identity` differs from the recorded identity, checked before and after collecting; deploy.sh bundles straight after building, so it costs nothing there. D-APOF gains a sentence when it lands. Test: editing a run script or the content set after the build stops the bundle.

## Context & constraints
Records: D-APOFYGVUKEGASUON (a moved checkout is recorded, not refused, for runs in a checkout), D-RD4M4XKIL3AKTVZI, D-SD7M4DRPYS7VCG7N (the build id is worked out in one place, the stamp). Another coder (task/quiet-before-lock) is changing deploy.sh's locking lines: keep away from them.

### Origin
Promoted from backlog: B-VM2A6U3LG2G2JISN The build announces the identity it recorded, and the stamp reads the checkout's own index

### Why
scripts/build.sh samples the stamp's identity twice (once for the identity files, once for the announced name), and `stamp.sh name` pipes `identity` through awk with no pipefail, so a failed identity exits 0 with nothing and core/build.rs announces `dev`: a build can announce a name its identity files do not carry. stamp.sh also reads the index through `rev-parse --git-path index`, which honours an inherited GIT_INDEX_FILE, where scripts/deps.sh unsets git's variables for the same hazard: "the real index" is whichever index the caller exported.

### Notes
- Overarching review 12, findings 1 and 2 (Fable-verified).
- build.sh takes MORK_BUILD_ID from the identity it recorded (`$built_from`, the awk deploy.sh uses); `stamp.sh name` then has no caller in build.sh: remove it (core/build.rs:2, stamp.sh:9-10 follow) or make it fail with identity.
- stamp.sh reads the checkout's own index with the git variables unset, as deps.sh does; test both through stamp-test.sh.
- `assume-unchanged` entries are a git edge nothing in the repo sets; at most a note.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
