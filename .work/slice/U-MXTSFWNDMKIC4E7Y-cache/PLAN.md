# Plan

Each task is a child unit on its own branch (`task/<name>`), validated on GitHub Actions, and leaves main a game two
players can play. Order: 1 first; then 2, 3 and 4, side by side; then 5. DESIGN.md's part for each says what and why;
this says what each changes and how it is shown.

## Steps
- [ ] The owner answers DESIGN.md's calls 1 to 6; a review of DESIGN.md after the answers are folded in
- [ ] 1. one-load
- [ ] 2. asset-packs (after 1; call 2 for the feed, call 6 for the source)
- [ ] 3. content-block (after 1)
- [ ] 4. placing (after 1, or any time)
- [ ] 5. cache (after 2, 3 and 4; calls 1, 3, 4 and 5)
- [ ] Slice close: evidence per criterion, the perf line, the amendments harvested

## Children

### 1. one-load: shared content loaded, checked and identified by construction (DESIGN part 1)
Changes:
- `core/src/content/mod.rs`: `Scope`, `PeerShared` and `Local` markers go; `Local: Content` with `load`,
  `Identified: Content` (moved from `core/src/identity.rs`'s bound) without one. The two base-set tests go.
- New `core/src/content/shared.rs`: `SharedContent::load` with the shared cross-file rules (worldgen roles against
  blocks, models against the asset packs); `ServerLocal`, `ClientLocal` and `validate_folder` with the local rules
  (habitus against the tick, the client's build block and crowd kind, the UI script, the client-server
  subscription rule). `WorldContent` goes; its users (tests' `test_world`, `server/src/block.rs`) take
  `SharedContent`.
- `core/src/identity.rs`: `MorkContentIdentity::of(&SharedContent)`, destructured without `..`; the source test
  that every `Identified` type is a field of `SharedContent` and every `Local` one of `ServerLocal` or
  `ClientLocal`.
- `core/src/announcement.rs`: `of_this_build(&SharedContent)`.
- `core/src/actors/manifest.rs`: `kinds` takes the dolls content and judges coverage; `kind_files` builds on it and
  stops validating dolls; `resolve` stops checking the listed packs. `core/src/actors/doll.rs#read_clips` stops
  validating roles.
- Callers: `tools/content/src/lib.rs#validate` is `validate_folder`; `server/src/main.rs#options`,
  `capi/src/settings.rs#MorkSettings::load`, `capi/src/actors.rs#kind_files`, `tools/assets/src/main.rs#fetch`
  (now with `dolls.json`) and `server/tests/support/mod.rs` load through the one load.
Holds: identities unchanged in value but for the structural schema digest (its sources change). No wire or C API
change.
Shown by: the source test; a test that a set breaking each moved cross-file rule fails `validate_folder` with the
rule's message; a test that a mob with a dolls entry and a doll without one fail `Manifest::kinds`; CI green.

### 2. asset-packs: a sorted set of digests (DESIGN part 2)
Changes:
- `core/src/content/assets.rs`: `asset_packs: BTreeMap<String, String>`, name to digest; the feeds per call 2;
  `assets/validate.rs` gains `validate_asset_pack_digest`.
- `content/shared/assets.libsonnet` per call 6 (recommended: imports `assets/skelly-release.json`).
- `tools/assets/src/pin.rs#agrees_with` compares digests; the unpacked folder's stamp format moves from
  `tools/assets/src/unpack.rs` into the core, and the content load fails, naming the pack and its digest, when the
  asset folder lacks a wanted pack or holds it at another digest.
- `core/src/announcement.rs`: names in sorted order; its test reads them so.
Holds: identity values change once; every peer's do alike, so no join breaks.
Shown by: the reorder test (two `assets.json` texts, packs in different orders, equal identities and announced
names); a digest test; a load test with a pack missing and one at another digest; CI green.

### 3. content-block: the rest of the peer-shared content in the block (DESIGN part 3)
Changes:
- `capi/src/actors.rs`, `capi/src/state.rs`: the held content record holds the palette, block colours, worldgen,
  the habitus table, the identity and the client's resolved build block and crowd kind, besides the kinds, all
  placed in the content block; the footprint counts them. A load with a null `assets_dir` holds no kinds.
  `begin_session` reads the palette and worldgen from the held content; session footprint without held content is
  `BadState`; release is `BadState` while any session is open.
- `MorkConfig` loses `blocks`, `worldgen`, `habitus`, `local`; `MorkSettings` loses those, `place_block`,
  `actor_kind` and `view.block_colours`. New `mork_core_content(core)` returns the borrowed `MorkContent`.
  `core/src/net/client.rs` judges the announcement against the held identity.
- `client/src/launch.c`, `window_main.c`, `visit.c`, `actors_scene.c`, `terrain.c`, `dig.c`: the client loads its
  content block from its `--content` folder at start, before it connects, and reads the palette's colours, its
  habitus and its build block from `mork_core_content`. The headless client loads with no assets folder.
- The module comment of `capi/src/actors.rs` says what the block holds now.
Holds: a client still plays only its own content (part 5 changes that); every scenario test passes unchanged in
meaning.
Shown by: the C API allocation test (content footprint, load and release: no net heap); tests that release is
`BadState` during a session without actors, and that a session footprint without content is `BadState`; the C
client's own tests and shots; CI green on both jobs.

### 4. placing: one way of putting a folder in place, in the core (DESIGN part 4)
Changes: `tools/support/src/placing.rs` moves into the core (beside `core/src/folders.rs`); mork-content and
mork-assets call it there; `mork-tool-support` goes if nothing else is left in it.
Holds: behaviour unchanged; a mechanical move.
Shown by: its tests moved with it; CI green.

### 5. cache: the client's content cache, its fetch and the join's content stage (DESIGN parts 4 and 5)
Changes:
- New `core/src/content/cache.rs`: the cache folder layout, placing an entry (verified through the one load),
  loading by identity (verified again; a mismatch removes the entry), the bound and its eviction.
- `capi`: `MorkConfig::cache_dir`; `mork_core_cache_folder`; `mork_core_content_cache_folder`; content footprint
  and load by identity; `mork_core_join` and `mork_core_decline_join`; the `AwaitingContent` connection state.
- `core/src/protocol.rs`: `ContentWant`, `ContentFile`, `ContentDone`; `Decline` retires `StructuralContent` and
  `FullContent` and appends `ContentMismatch`, `AssetPackMissing`, `ContentUnusable`; `disagreement` judges protocol
  and worldgen only. `content/local/declines.libsonnet` words the three.
- `core/src/net/client.rs#join` and `server/src/session.rs#join`: the content stage; the server keeps its shared
  files' bytes in its block and counts the content it sends; its patience between Announce and Join is a
  `server.json` value.
- `client.json`: the cache's entry bound. The C client: `--cache`, connect, wait for `AwaitingContent`, release and
  load by identity, join; the crowd and doll close-up scenes cache their folder and load by identity.
- The missing asset pack's path per call 1 (recommended: decline with `AssetPackMissing`).
Shown by: the scenario tests of DESIGN part 5 (fetch, refetch, another server's content, refusal, missing asset
pack); C API tests of the join before content and of a decline from the client; join time, cached and with a
fetch, measured on the reference machine through `mise run deploy`, for the perf line.

## Verification
- Criterion 1 (refetch and refusal): task 5's scenario tests, named in Evidence with the CI run.
- Criterion 2 (everything shared in the block, no net heap): task 3's footprint and allocation tests, and
  `MorkConfig`'s and `MorkSettings`' fields in the generated header.
- Criterion 3 (one load, by construction): task 1's source test and `validate_folder`'s callers; a grep for
  `::load(` of an `Identified` type outside `SharedContent` finds none.
- Criterion 4 (doll coverage at one stage, a role map validated once): task 1's `Manifest::kinds` tests; a grep
  for `RoleMap::validate` and `.validate()` on dolls outside parse finds none.
- Criterion 5 (sorted set, digests in the identity, reorder): task 2's tests.
- Criterion 6 (the missing asset pack): the owner's answer to call 1 in Log, and task 5's scenario test.
- Perf: task 5's measured join times on the reference machine; content load time is part of them.
