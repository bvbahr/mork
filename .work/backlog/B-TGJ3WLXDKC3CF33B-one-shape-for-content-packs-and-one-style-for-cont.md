---
created: 2026-12-08
---

# B-TGJ3WLXDKC3CF33B The test content pack takes the ordinary pack shape, and tests tell the decline messages apart

## Why
The base set's content packs are { blocks: …, actors: … }, keyed and merged by pack.merged (content/lib/pack.ts), while content/packs/mork.test.ts emits compiled file keys ('blocks.json': keyed(…)) and builds its keys by hand. Two shapes for one thing is what a modder copies wrong. Separately, a test that accepts the common suffix of two decline messages passes when one is shown for the other, so each message needs a test that tells it from the rest.

## Notes
From the second overarching review of 2026-12-08 (part 3, P13), narrowed when content moved to TypeScript (the Jsonnet style complaint went with Jsonnet).
- The test content pack takes the base set's content packs' shape and is assembled by a set.
- Tests distinguish the decline messages rather than accepting their common suffix.
- Done by task/naming-calls: server extents use `ExtentContent`, and packs are qualified as content packs or asset packs.
- Task/one-load made `dolls.json` peer-shared and included every structural source in `PROTOCOL_SOURCES`. Protocol disagreement is judged before structural-content disagreement, so the local-dolls location exception and the schema-only `StructuralContent` remedy no longer apply.
- Done by task/asset-packs: asset packs are tuning (D-2SMYAVH65PNJUJ37), so a server of other asset packs differs in the full digest only and is declined as `FullContent`, whose text (`full_content`, content/local/declines.ts) names asset packs; `structural_content` no longer does, so it no longer blames asset packs for a content-pack mismatch. The decline for an asset pack a client's folder lacks is slice/cache's `AssetPackMissing` (task 5). The texts' final wording is the owner's.
