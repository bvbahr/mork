---
created: 2026-12-15
---

# B-TQRIQ5HPHRPZIEFD The habitus's schema is no protocol source, so a change to it moves no digest

## Why
`core/src/content/habitus.rs` holds part of a shared file's schema (the habitus, its flight among it), yet it is no protocol source: the rule in `the_protocol_sources_are_the_layout_the_one_load_and_every_shared_files_schema` names only files that `impl Identified` or `Structural`, so a change to the habitus's schema moves no digest (D-4Y4EBIKXBMFBDA77). The movement values the wire carries are named by value in the protocol's tests, which covers them today. Predates task/devtools-tracer, found in its review. Related: B-TOGTQ46R3PBUGNPZ (the order of the habitus's digest feeds).

## Done-when
- a change to the habitus's schema moves the protocol or content digest, held by the protocol sources test

## Notes
- From task/devtools-tracer (U-XW575WHSGD76YXHU), its harvest.
