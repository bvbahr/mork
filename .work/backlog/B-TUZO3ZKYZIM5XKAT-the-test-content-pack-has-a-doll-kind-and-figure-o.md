---
created: 2026-12-08
---

# B-TUZO3ZKYZIM5XKAT The test content pack has a doll kind with its own DollContent; doll mechanism tests load it through one helper

## Why
The doll's mechanism tests run on the base set, so tuning the base set's player doll moves tests that are not about the base set, against D-4YGMDV6C6WHJW46H; and four copies of one helper let a rule changed in one stay old in the others.

## Notes
From overarching review 4 (H1), 2026-12-08.
- Give the test content pack a doll kind with its own `DollContent` (content/packs/mork.test.libsonnet); content/sets/test-doll.jsonnet stops importing mork.body.
- Move the four copies of "resolve the doll's files and load its DollContent" into mork_test_support, one helper: with_doll (core/tests/actor_conformance.rs, core/tests/actor_table.rs), files() (core/tests/doll.rs) and with_tables (capi/src/remotes/tests.rs).
- The base set only for tests about the base set (D-4YGMDV6C6WHJW46H).
