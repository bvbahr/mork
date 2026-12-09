---
created: 2026-12-09
priority: '2'
---

# B-VM2A6U3LG2G2JISN The build announces the identity it recorded, and the stamp reads the checkout's own index

## Why
scripts/build.sh samples the stamp's identity twice (once for the identity files, once for the announced name), and `stamp.sh name` pipes `identity` through awk with no pipefail, so a failed identity exits 0 with nothing and core/build.rs announces `dev`: a build can announce a name its identity files do not carry. stamp.sh also reads the index through `rev-parse --git-path index`, which honours an inherited GIT_INDEX_FILE, where scripts/deps.sh unsets git's variables for the same hazard: "the real index" is whichever index the caller exported.

## Notes
- Overarching review 12, findings 1 and 2 (Fable-verified).
- build.sh takes MORK_BUILD_ID from the identity it recorded (`$built_from`, the awk deploy.sh uses); `stamp.sh name` then has no caller in build.sh: remove it (core/build.rs:2, stamp.sh:9-10 follow) or make it fail with identity.
- stamp.sh reads the checkout's own index with the git variables unset, as deps.sh does; test both through stamp-test.sh.
- `assume-unchanged` entries are a git edge nothing in the repo sets; at most a note.
