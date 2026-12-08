---
phase: finalize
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
The lead merges to main last and finalizes with the harvest and the record fixes.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- slice/content at e2edd48 (unreviewed, unmerged): blocks keyed pack:name and numbered by sorted name, worldgen takes blocks by role, actor kinds keyed with a model, player kind apart; an overlay adds a block with no code change (tools/content/tests/new_block.rs); structural identity test passes (schema 4); suite 106 s of 120 s (one load-noise failure of the fresh-chunk edits test, passed on rerun), check 9 s; world unchanged (same box hashed by bare names gives the old pin)
- rob1 before (main 814ac09) and after, governor performance in both: GPU frame p99 6.4-6.5 ms both, terrain GPU p99 5.2 ms both, memory 134.2 to 134.4 MB, server block +232 B, chunk generation p50 78 to 83 us, client mesh job p50 536-560 to 584-608 us (about 8 %, unexplained, off the main thread); logs under /opt/coding/share/mork/content/
- Owner's calls applied at fd5e194 (after merging main, a0adbc9): 89888de brick in mork.building-blocks, mork.deadvox.site-generation; 49fba1f each kind's entry carries {model, body}, movement.json gone, BodyContent/MorkBody in core/src/content/body.rs, a fixed BodyTable on the server, each actor steps, aims and blocks placement with its own kind's body (test: a block where a player stands is Occupied, where the test crawler stands is placed), mork.test declares its own kinds and the tests run on it, overlays via overlaid(); 1835dc1 MorkBlockId, header.sh refuses unprefixed typedefs (shown failing on TopsChanged first); fd5e194 frame-run marks for content sizing and load. Identity tests (tools/content/tests/identity.rs): tuned values keep the structural identity and move the digest; structural ones move it. CI green: 47935512693 (111 s), 47938134085 (106 s), 47940337684 at fd5e194 (108 s), linux and windows. rob1 under heavy foreign load (others 15-106 cpu-s per 25 s), powersave, main 4 runs vs branch 5: content block 967616 B both; content load 3.1-5.3 vs 3.5-5.8 ms; chunk gen p50 121-140 vs 128-146 us; terrain GPU p99 5120-5247 vs 5120-5311 us; mesh-job p50 592-824 (median about 656) vs 688-768 (median 736) us, about 10 % up, unexplained (hypothesis: the block table shares a cache line with Session.free_pages' Mutex). Logs: /tmp/claude-1001/s/201058435993/scratchpad/U-XYQ6EMFPBXXITYE5/runs/. A Fable review is running.
- Fable review of main...fd5e194 (2026-12-08): merge after fixes. BodyTable passes D-NQZOY45L24TQMRQ7 (fixed [BodyContent; 64], counted, no growth). Must: server integration tests default to shipped content (support/mod.rs:53); records outdated (refs into the deleted core/src/content.rs in D-2A5WZM4ZFZPHHUAU, D-4CXQJOFPTWSCCYRH, D-6SOY4R5SXJMLFWWL, D-NQZOY45L24TQMRQ7; D-VAPE6NASTUK2KL6Y superseded by overlays; PILLARS.md:20; B-CSKQYWQYZW6VO6XB and B-JL7IMI3R6XCKTFPP done; 5b/5c hashing note). Should: player_kind vs bodies unchecked at start; a kind's model structural against D-4LRBHAGACUTIZZP6 (lead: tunable, and qualify model with its pack, dropping the top-level pack, for the avatar); C API docs; test set imports base. Mesh-job p50: false sharing refuted by the layout; only lay/flood_blocks changed (stride 3, ~1-2 %); backlogged. Fixes sent to the worker.
- Owner on the name (avatar sheet comment and chat, 2026-12-08): 'body' collides with the composer's Body, the skelly.body pack and the first-person own body; physique and physicalBody weighed; habitus chosen. Worker renaming.
- Review fixes at 3281fb7 (CI 47944193738 green, 104 s) and the habitus rename at 63e10fc (CI 47946978378 green, linux and windows, 109 s): MorkHabitus (defined once in its doc), HabitusTable, core/src/content/habitus.rs, MorkSettings/MorkConfig/CoreApi .habitus, kinds {model, habitus} in mork.bestiary, mork.body and mork.test; no remaining 'body' means the habitus. Lead's naming answers: one type MorkHabitus; the pack mork.body stays (mirrors skelly.body); movement.rs's box becomes Collider; the table getter habitus_table().
- Naming calls at 863b945: movement.rs's box is Collider, the table getter habitus_table() and ServerOptions.habitus_table, player_habitus() for the one; CI 47949115859 green, linux and windows, 108 s. Waiting on fit's landing to merge main.
- Merged origin/main d2e52fe (fit, the input stream tidy, identity's start failures). Main's core/src/content.rs changes carried into the split modules: the view sized from client.json's world.view (ClientViewContent, MorkPumpLimits, check_pump_limits in client.rs; KEPT_RING_METRES, answers_per_tick, chunk_answers_in_flight in server.rs); StartFailure and StartFailureContent in core/src/content/start_failures.rs; MORK_TEXT_BYTES and check_player_text in core/src/content/player_text.rs, shared by refusals and start failures; content/start_failures.json as content/local/start_failures.libsonnet in common.libsonnet; small-view set overlays world.view; far-view set and frame-far.sh dropped as main dropped them; start_failures threaded through MorkSettings::from_content, which derives place_block itself; MORK_API_VERSION 17; tools/content validates start failures and checks kept chunks and columns against what the server lets a client follow. Locally: clippy and fmt clean, 356 of 371 targeted tests pass (12 need fixtures not built here; one, a_join_among_seven_idle_players_misses_no_tick, timed out at its 20 s step limit under a host load of 17 and passed alone).
- CI on the merge (80aa8e7, run 47962502180) failed on linux only: main's exposed-key scenario started its client without --content, which the Jsonnet content folder no longer serves; 1009e8902 starts it, and the APPDATA one, on the compiled shipped set. CI 47964875994 green, linux and windows: check 21 s of 60, the suite but its drawn steps 83 s of 105.
- Fable review of the merge (80aa8e7, 1009e89): faithful, no must-fix. Its should-fix and nits at f9e7246: reach_chunks, KEPT_RING_METRES, chunks_in_reach and columns_lighting in core/src/content/reach.rs, owned by neither side; the kept-versus-followed rule only in tools/content (core's duplicate test dropped); the APPDATA visit on the small view; test wording (the test content, the client's view). Merged origin/main (the suite stamp) at 256be46, no conflicts. CI 47967596132 green, linux and windows: check 15 s of 60, the suite but its drawn steps 80 s of 105.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf: no budget moved; frame, terrain GPU and memory match main within noise; mesh job p50 about 8 % higher on rob1, cause not found. Candidates: bundle.sh prints its folder on stdout, so every step inside it sends its own output to stderr; a core constant used in a struct crossing the C API must be MORK_-prefixed and re-declared in capi with an assertion. (closing commit; mesh job B-LWMKKTRSYI2UETCN; bundle.sh's stdout is said beside the code in scripts/bundle.sh; the MORK_ constant rule is L-MBYDBFPQBMMOMQMV and D-4SQBHPR4NLSROU5T)
- [x] backlog: the branch still spawns kind 0 in tests and defaults (server/src/sim.rs:920, :996, server/src/actors.rs:88, :148, server/src/block.rs:158), now bogling; go through player_kind (Fable sheet review) (obsolete: every spawn takes habitus_table.player_kind(); the 0 left in server/src/actors.rs#NOBODY fills empty wire slots)
- [x] decision: confirm roles.walls, a positional list in peer-shared worldgen content, as the exception D-4E4CXEBLW34HYYGO allows against D-KXNRJ3JUHPPXMNEZ's wording (D-4E4CXEBLW34HYYGO, D-KXNRJ3JUHPPXMNEZ)
- [x] decision: (owner, sheet 2026-12-07-identity-content) the body (movement, size, eye, reach) is keyed per actor kind now, in each kind's entry; pre-pre-alpha needs no save compatibility (D-X2RP3UPR2HQ62XAI)
- [x] decision: (owner) packs follow skelly's partition: brick moves to a new mork.building-blocks; mork.deadvox.worldgen becomes mork.deadvox.site-generation (D-BAKQADQCDHI5VPAG)
- [x] decision: (owner, follow-up sheet, after weighing authored numbers) numbering stays sorted by name, D-KXNRJ3JUHPPXMNEZ stands (D-KXNRJ3JUHPPXMNEZ)
- [x] decision: a body (movement, size, eye, reach) is part of each actor kind's entry; the server keeps a fixed table of one body per kind; supersedes movement.json (D-X2RP3UPR2HQ62XAI)
- [x] decision: every type in the C header carries the Mork prefix, and header.sh enforces it (D-4SQBHPR4NLSROU5T)
- [x] learning: deploy runs with the same unit and run name write to one log folder; copy each run's logs out before the next (L-F6CYOPBOJF6EGS23)
- [x] learning: git commit without paths takes everything staged, an earlier git mv included (L-UZHQIKQK6UTE2KH4)
- [x] backlog: scenario tests run on the shipped base set, not the test set (maybe as wanted: they measure the shipped world) (B-AYIYTW7QWW5E52KW)
- [x] decision: fix D-2A5WZM4ZFZPHHUAU's ref to core/src/content/body.rs#BodyContent (D-2A5WZM4ZFZPHHUAU)
- [x] decision: a kind's model is tunable (nothing stored depends on it), as a block's colour is (D-4LRBHAGACUTIZZP6); a kind's model names its asset pack (D-X2RP3UPR2HQ62XAI)
- [x] lead at finalize: fix refs and texts in D-2A5WZM4ZFZPHHUAU, D-4CXQJOFPTWSCCYRH, D-6SOY4R5SXJMLFWWL, D-NQZOY45L24TQMRQ7, D-2SMYAVH65PNJUJ37; supersede D-VAPE6NASTUK2KL6Y by D-4YGMDV6C6WHJW46H; PILLARS.md:20; drop B-CSKQYWQYZW6VO6XB and B-JL7IMI3R6XCKTFPP as done (refs and texts fixed, with D-AJ7XTDFRVXWW5TVH, D-GMUQHCL2EVCVVUDV, D-H5IHV2IDAGC7ZF3S, D-U5OHKI2VEOLJ6MUD, D-ZNEPML7YU2PGJMU4, D-QM2KRIGLVLWDQP7E, L-EOVEURXNV3KQTXUJ; D-4YGMDV6C6WHJW46H supersedes D-VAPE6NASTUK2KL6Y; B-CSKQYWQYZW6VO6XB and B-JL7IMI3R6XCKTFPP dropped, the latter's OtherContent line as B-TGZE3NA525SGN5CY)
- [x] learning: a client or server started without --content finds no client.json or server.json: content/ holds Jsonnet now, so every script passes a compiled set (main's exposed-key and APPDATA scenarios broke on it) (L-5VA4VG3NYQBTN3RW)
- [x] backlog: a_join_among_seven_idle_players_misses_no_tick hits its 20 s debug step limit under host load (17); passes alone (B-YTLFD7BIR44M42EC)
- [x] decision: (naming, for the owner) the module shared by refusals and start failures is core/src/content/player_text.rs, after check_player_text; MorkSettings::from_content derives place_block itself (closing commit; the lead keeps player_text.rs)
- [x] decision: a kind's size, eyes, reach and movement are its habitus (owner, 2026-12-08: a term the reader learns from its doc rather than assumes); body keeps its other meanings (the composer's rig, the skelly.body pack, the first-person own body) (D-X2RP3UPR2HQ62XAI)

## Log
- 2026-12-07 initialized
- 2026-12-07 design pass and an Opus review of its calls done; the review corrected facts, moved the unread values to slices 10 and 12, and added the schema-conventions and test-content calls; notes for the slice: pin worldgen by block name, a declared maximum of block kinds, integers past 2^53 as strings, rsjsonnet 0.5.1 or go-jsonnet as the evaluator, the 5c cache key (structural identity or digest) is open
- 2026-12-07 phase initialize → execute
- 2026-12-07 owner answered the content sheet: every call as recommended; decisions D-KXNRJ3JUHPPXMNEZ, D-4E4CXEBLW34HYYGO, D-4YGMDV6C6WHJW46H, D-4LRBHAGACUTIZZP6; no base:zombie, names derive from skelly's mod partitioning
- 2026-12-07 owner answered 2026-12-07-identity-content: key the body per kind now (in the kind's entry), follow skelly (brick to mork.building-blocks, worldgen to site-generation; no save compatibility needed pre-pre-alpha); questioned the sorted numbering rule, preferring authored numbers: follow-up sheet
- 2026-12-08 phase execute → finalize
