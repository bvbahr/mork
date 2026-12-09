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
- Done by task/asset-packs: asset packs are tuning (D-2SMYAVH65PNJUJ37), so a server of other asset packs differs in the full digest only and is declined as `FullContent`, whose text (`full_content`, content/local/declines.libsonnet) names asset packs; `structural_content` no longer does, so it no longer blames asset packs for a content-pack mismatch. The decline for an asset pack a client's folder lacks is slice/cache's `AssetPackMissing` (task 5). The texts' final wording is the owner's.
- Remaining: the test content pack's shape, consistent Jsonnet style, and tests that distinguish the messages rather than accepting their common suffix.
