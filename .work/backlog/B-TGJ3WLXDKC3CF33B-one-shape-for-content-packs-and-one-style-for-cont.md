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
- Done by task/naming-calls (owner, overarching-2 sheet: server-extents = nest, pack-words = qualify; D-WBK5FRXWG7ZVCJJW): the server's view distance, sim's reach and interest already use `ExtentContent` (core/src/content/server.rs), and packs are qualified as content packs or asset packs. Remaining: the test content pack's shape, Jsonnet style, the location of local dolls content, and the structural-decline text (below).
- Overarching review 4 (F13): dolls.json is Local but is authored in a content pack (content/packs/mork.body.libsonnet); every other Local file is under content/local, the split content/sets/common.libsonnet describes. One place for Local files, or the split says why dolls.json is the exception.
- Overarching review 6 (F2): STRUCTURAL_SCHEMA_DIGEST is fed into the structural digest (core/src/identity.rs, MorkContentIdentity::of), so two builds with identical content packs and asset packs but different schemas are declined StructuralContent, and the player text (content/local/declines.libsonnet) tells them to match game content, which cannot mend it. Cover a schema-only disagreement with identical packs: name an asset-pack mismatch when it is established (equal asset-pack names do not prove a content-pack mismatch); where the schema cannot be told apart, say 'The server and client disagree about how this world is encoded. Use compatible game builds and content.' Test the distinct messages, not their common suffix: scripts/client-test.sh's declined join accepts 'asset packs differ' from the shared text today.
- From task/schema-identity: since then two builds whose structural source files differ in any byte (a comment, a validator) are declined StructuralContent with identical packs, so a schema-only disagreement is common between builds, not rare, and the decline text that blames the packs misleads more often.
