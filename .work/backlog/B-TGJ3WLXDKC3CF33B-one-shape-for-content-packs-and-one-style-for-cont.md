---
created: 2026-12-08
---

# B-TGJ3WLXDKC3CF33B One shape for content packs and one style for content's Jsonnet

## Why
The product packs are { blocks: …, actors: … }, keyed and merged by pack.merged (content/lib/pack.libsonnet), while content/packs/mork.test.libsonnet emits compiled files ('blocks.json': pack.keyed(…)) and builds its keys by hand. content/local/*.libsonnet and content/shared/assets.libsonnet keep the JSON-quoted keys of the rename where the packs use Jsonnet style, and client.libsonnet mixes both. The client nests its view distance (world.view_distance.horizontal_m, vertical_m) while the server keeps flat pairs (view_distance_horizontal_m, sim_horizontal_m, interest_horizontal_m and their verticals). Two shapes for one thing is what a modder copies wrong.

## Notes
From the second overarching review of 2026-12-08 (part 3, P13).
- The test pack takes the product packs' shape and is assembled by a set.
- One Jsonnet style across content/local, content/shared and the packs.
- The server's three extents nest as the client's view distance does, one nested type that also carries B-AIOMJ7QD6BYJOW3U's bound, with task/naming-calls' "view distance" rename (owner call: server-extents).
