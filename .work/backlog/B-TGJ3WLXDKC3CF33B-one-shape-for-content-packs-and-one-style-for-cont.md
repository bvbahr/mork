---
created: 2026-12-08
---

# B-TGJ3WLXDKC3CF33B One shape for content packs and one style for content's Jsonnet

## Why
The base set's content packs are { blocks: …, actors: … }, keyed and merged by pack.merged (content/lib/pack.libsonnet), while content/packs/mork.test.libsonnet emits compiled files ('blocks.json': pack.keyed(…)) and builds its keys by hand. content/local/*.libsonnet and content/shared/assets.libsonnet keep the JSON-quoted keys of the rename where the packs use Jsonnet style, and client.libsonnet mixes both. Two shapes for one thing is what a modder copies wrong.

## Notes
From the second overarching review of 2026-12-08 (part 3, P13).
- The test content pack takes the base set's content packs' shape and is assembled by a set.
- One Jsonnet style across content/local, content/shared and the packs.
- Done by task/naming-calls: server extents use `ExtentContent`, and packs are qualified as content packs or asset packs.
- Task/one-load made `dolls.json` peer-shared and included every structural source in `PROTOCOL_SOURCES`. Protocol disagreement is judged before structural-content disagreement, so the local-dolls location exception and the schema-only `StructuralContent` remedy no longer apply.
- Remaining: the test content pack's shape, consistent Jsonnet style, an asset-pack-specific decline message when an asset-pack mismatch is established, and tests that distinguish the messages rather than accepting their common suffix. Equal asset-pack names do not prove a content-pack mismatch.
