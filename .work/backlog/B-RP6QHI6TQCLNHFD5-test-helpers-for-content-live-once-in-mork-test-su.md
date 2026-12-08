---
created: 2026-12-08
---

# B-RP6QHI6TQCLNHFD5 Test helpers for content live once, in mork-test-support

## Why
Each crate grew its own content helpers: test_world and test_block are written twice word for word (core/src/content/mod.rs, server/src/block.rs), server/tests/support and capi/tests/c_api.rs each have their own content_folder, set names are bare literals in about eight places (compiled("base"), compiled("test")) and capi/src/settings.rs bypasses shipped(). Assets and fixtures each read MORK_OUT raw with a message of their own, tools/content/tests/overlay.rs rebuilds the content path tests/support has, and the MORK_CONTENT override exists only for the server scenarios. A rule changed in one copy stays old in the others.

## Notes
From the second overarching review of 2026-12-08 (part 3, P8). mork-test-support owns out(), assets(), fixtures(), shipped() and test_set(); the typed loaders live once, exported from core behind a feature, since test-support cannot depend on core. Name the shipped set as the owner calls it (owner call: base-name).
- Overarching review 4 (H5), server/tests: world.rs's lay_roof hand-rolls support::fill; join, hold, landed, STILL and FORWARD are copied in doll.rs, scenarios/walk.rs and scenarios/keys.rs; support/mod.rs's load_actors reads MORK_OUT/assets itself instead of mork_test_support::assets::unpacked().
