---
created: 2026-12-08
---

# B-TGJ3WLXDKC3CF33B One shape for content packs and one style for content's Jsonnet

## Why
The base set's content packs are { blocks: …, actors: … }, keyed and merged by pack.merged (content/lib/pack.libsonnet), while content/packs/mork.test.libsonnet emits compiled files ('blocks.json': pack.keyed(…)) and builds its keys by hand. content/local/*.libsonnet and content/shared/assets.libsonnet keep the JSON-quoted keys of the rename where the packs use Jsonnet style, and client.libsonnet mixes both. The client nests its view distance (world.view_distance.horizontal_m, vertical_m) while the server keeps flat pairs (view_distance_horizontal_m, sim_horizontal_m, interest_horizontal_m and their verticals). Two shapes for one thing is what a modder copies wrong.

## Notes
From the second overarching review of 2026-12-08 (part 3, P13).
- The test pack takes the base set's content packs' shape and is assembled by a set.
- One Jsonnet style across content/local, content/shared and the packs.
- The server's three extents nest as the client's view distance does, one nested extent type for view, sim and interest that also carries B-AIOMJ7QD6BYJOW3U's bound. Owner, overarching-2 sheet (server-extents = nest): settled; the naming coder does it next, with the renames of D-WBK5FRXWG7ZVCJJW (task/naming-calls U-VRQ5WAI6APVLYGPS): ServerWorldContent's view_distance_, sim_ and interest_ horizontal_m/vertical_m pairs (core/src/content/server.rs) and content/local/server.libsonnet, with their readers in server/src/block.rs, server/src/sim.rs, server/tests/world.rs and server/tests/scenarios/terrain.rs.
- Pack words, owner, overarching-2 sheet (pack-words = qualify; D-WBK5FRXWG7ZVCJJW): always "content pack" and "asset pack", in code, comments and player text; the join text says which differs. The naming coder does it with the extents.
- Overarching review 4 (F13): dolls.json is Local but is authored in a content pack (content/packs/mork.body.libsonnet); every other Local file is under content/local, the split content/sets/common.libsonnet describes. One place for Local files, or the split says why dolls.json is the exception.
- task/naming-calls (merged a334563): the structural decline says 'content packs or asset packs differ', true but not which; say which of the two (a second decline code, or the client comparing the announced asset pack names with its own).
