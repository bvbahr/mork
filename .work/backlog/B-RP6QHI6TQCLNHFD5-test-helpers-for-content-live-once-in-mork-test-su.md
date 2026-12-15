---
created: 2026-12-08
---

# B-RP6QHI6TQCLNHFD5 Test helpers for content live once, in mork-test-support, and the doll's mechanism tests load a test doll

## Why
Each crate grew its own content helpers: test_world and test_block are written twice word for word (core/src/content/mod.rs, server/src/block.rs), server/tests/support and capi/tests/c_api.rs each have their own content_folder, set names are bare literals in about eight places (compiled("base"), compiled("test")) and capi/src/settings.rs bypasses base(). Assets and fixtures each read MORK_OUT raw with a message of their own, tools/content/tests/overlay.rs rebuilds the content path tests/support has, and the MORK_CONTENT override exists only for the server scenarios. A rule changed in one copy stays old in the others. The doll's mechanism tests run on the base set, so tuning the base set's player doll moves tests that are not about the base set, against D-AMIDXHPWYNKEHYTE.

## Notes
From the second overarching review of 2026-12-08 (part 3, P8). mork-test-support owns out(), assets(), fixtures(), base() and test_set(); the typed loaders live once, exported from core behind a feature, since test-support cannot depend on core.
- Overarching review 4 (H5), server/tests: world.rs's lay_roof hand-rolls support::fill; join, hold, landed, STILL and FORWARD are copied in doll.rs, scenarios/walk.rs and scenarios/keys.rs; support/mod.rs's load_actors reads MORK_OUT/assets itself instead of mork_test_support::assets::unpacked().
- Merged from B-TUZO3ZKYZIM5XKAT (overarching review 4, H1): give the test content pack a doll kind with its own `DollContent` (content/packs/mork.test.ts), so content/sets/test-doll.content.ts stops importing mork.body and the doll's mechanism tests stop moving when the base set's doll is tuned (D-AMIDXHPWYNKEHYTE). Move the four copies of "resolve the doll's files and load its DollContent" into mork_test_support, one helper: with_doll (core/tests/actor_conformance.rs, core/tests/actor_table.rs), files() (core/tests/doll.rs) and with_tables (capi/src/remotes/tests.rs). The base set only for tests about the base set.
- Absorbed the pack-shape half of B-TGJ3WLXDKC3CF33B (second overarching review of 2026-12-08, part 3, P13): the base set's content packs are { blocks: …, actors: … }, keyed and merged by pack.merged (content/lib/pack.ts), while content/packs/mork.test.ts emits compiled file keys ('blocks.json': keyed(…)) and builds its keys by hand; two shapes for one thing is what a modder copies wrong. The test content pack takes the base set's content packs' shape and is assembled by a set.
