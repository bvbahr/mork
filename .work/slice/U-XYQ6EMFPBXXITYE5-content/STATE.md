---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-07
success_criteria:
  - Block ids, worldgen's reference to blocks and where the pipeline runs are decided and recorded (review F6)
  - Base content compiled from Jsonnet at build time holds the block palette with its light, solidity and colour, worldgen's role table and shape numbers, movement and the actor kinds, in namespaced keyed maps numbered by sorted name
  - A new block added in content needs no code change, proven by a test on an overlay
  - Tuning a value keeps the structural identity and changes the full digest, proven by a test; a structural change moves the structural identity
  - Test content and measured-run variants are overlays stating only what they change, and mechanism tests run on a test pack in the repo
  - Content load time and footprint, chunk generation and terrain's GPU time are measured on rob1 against the budgets, before and after
---

# slice/content

## Purpose
Slice 5b of shared-world's PLAN.md: the declarative pipeline and the base content that holds every value the milestone uses.

## Scope
In:
- The Jsonnet-to-JSON compile tool and its place in build, test, bundle and CI (D-4YGMDV6C6WHJW46H).
- One pack loaded and identified by construction, in the content block on both peers (D-VJ4AJBXXRDPTBKNA, B-H7WQF7SAJOMQ55JR, B-GE4IO7DBECSNTNTK).
- The name registry and the palette sized by content (D-KXNRJ3JUHPPXMNEZ); block light, solidity and colour in the block's entry (D-4LRBHAGACUTIZZP6); the spawn-kit block dropped.
- Worldgen's role table and shape numbers in content, the pin taken by block name (D-4E4CXEBLW34HYYGO).
- Actor kinds as a registry with a model field; a player kind apart from the monster kinds.
- Overlays for test content and variants, and the test pack.

Out:
- Items, the spawn kit and the glowstick (slice 10) and perception values (slice 12): each enters content with its reader (owner, 2026-12-07).
- The cache, pack fetch and per-pack digests (5c); third-party packs, stacking and CEL (moddable).
- Opening worldgen beyond a one-to-one lift of today's numbers.

## Context & constraints
- The owner's calls are on /opt/coding/share/mork/drive-calls/2026-12-07-content.ask.json, all answered as recommended after an Opus review of the options.
- Owner on names: a zombie is not base content, so no base:zombie; pack partitioning and names derive from how skelly partitions its mods (~/devel/skelly, ~/devel/skelly-assets), read at the slice's start and proposed before content is written.
- Owner on the glowstick: lying on the ground it is an item that is not held, never a block (for slice 10). The dropped spawn-kit block's emission of 10 is the only record of its intended light level.
- Dig (6c) touches the same files; the split of core/src/content.rs goes first, as a pure move, after dig merges.
- Evaluator: rsjsonnet 0.5.1 builds on the pinned toolchain, go-jsonnet is in mise; jrsonnet has no stable release since 2021.
- Open for 5c, not here: whether the cache is keyed by the structural identity or the digest, and the width of the identities.

## Next
Owner's calls applied (Harvest, Log). Open on the owner: the numbering rule (sorted or authored), /home/agent1/.local/state/dert/shelf/-home-agent1-devel-mork/drive-calls/2026-12-07-followups.ask.json. Agent work: key the body per kind in each kind's entry; brick to a new mork.building-blocks; mork.deadvox.worldgen to mork.deadvox.site-generation; test set must not lean on shipped actors.json and movement.json; measure content load time alone; Windows build on CI's windows job; prefix BlockId in the C header; kind 0 spawns to player_kind; the mesh job's 8 % on rob1 found or backlogged as perf. Merges last, after fit; the numbering answer may change its scope.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- slice/content at e2edd48 (unreviewed, unmerged): blocks keyed pack:name and numbered by sorted name, worldgen takes blocks by role, actor kinds keyed with a model, player kind apart; an overlay adds a block with no code change (tools/content/tests/new_block.rs); structural identity test passes (schema 4); suite 106 s of 120 s (one load-noise failure of the fresh-chunk edits test, passed on rerun), check 9 s; world unchanged (same box hashed by bare names gives the old pin)
- rob1 before (main 814ac09) and after, governor performance in both: GPU frame p99 6.4-6.5 ms both, terrain GPU p99 5.2 ms both, memory 134.2 to 134.4 MB, server block +232 B, chunk generation p50 78 to 83 us, client mesh job p50 536-560 to 584-608 us (about 8 %, unexplained, off the main thread); logs under /opt/coding/share/mork/content/

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: no budget moved; frame, terrain GPU and memory match main within noise; mesh job p50 about 8 % higher on rob1, cause not found. Candidates: bundle.sh prints its folder on stdout, so every step inside it sends its own output to stderr; a core constant used in a struct crossing the C API must be MORK_-prefixed and re-declared in capi with an assertion.
- [ ] backlog: the branch still spawns kind 0 in tests and defaults (server/src/sim.rs:920, :996, server/src/actors.rs:88, :148, server/src/block.rs:158), now bogling; go through player_kind (Fable sheet review)
- [ ] decision: confirm roles.walls, a positional list in peer-shared worldgen content, as the exception D-4E4CXEBLW34HYYGO allows against D-KXNRJ3JUHPPXMNEZ's wording
- [ ] decision: (owner, sheet 2026-12-07-identity-content) the body (movement, size, eye, reach) is keyed per actor kind now, in each kind's entry; pre-pre-alpha needs no save compatibility
- [ ] decision: (owner) packs follow skelly's partition: brick moves to a new mork.building-blocks; mork.deadvox.worldgen becomes mork.deadvox.site-generation

## Log
- 2026-12-07 initialized
- 2026-12-07 design pass and an Opus review of its calls done; the review corrected facts, moved the unread values to slices 10 and 12, and added the schema-conventions and test-content calls; notes for the slice: pin worldgen by block name, a declared maximum of block kinds, integers past 2^53 as strings, rsjsonnet 0.5.1 or go-jsonnet as the evaluator, the 5c cache key (structural identity or digest) is open
- 2026-12-07 phase initialize → execute
- 2026-12-07 owner answered the content sheet: every call as recommended; decisions D-KXNRJ3JUHPPXMNEZ, D-4E4CXEBLW34HYYGO, D-4YGMDV6C6WHJW46H, D-4LRBHAGACUTIZZP6; no base:zombie, names derive from skelly's mod partitioning
- 2026-12-07 owner answered 2026-12-07-identity-content: key the body per kind now (in the kind's entry), follow skelly (brick to mork.building-blocks, worldgen to site-generation; no save compatibility needed pre-pre-alpha); questioned the sorted numbering rule, preferring authored numbers: follow-up sheet
