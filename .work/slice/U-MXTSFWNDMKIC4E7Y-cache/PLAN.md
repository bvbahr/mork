# Plan

Each task is a child unit on its own branch (`task/<name>`), validated on GitHub Actions, and leaves main a game two
players can play. Order: 1, 2, 3, 4, 5, one after another: 2 before 3 because both rewrite `capi/src/actors.rs`'s
load, 4 needs 3's block and 5 needs 4's cache. DESIGN.md's part for each says what and why; this says what each
changes, how it is shown, and its perf line (D-N7G7P7MV55V2NHX2).

## Steps

Owner gates: answered 2026-12-09 on drive-calls/2026-12-09-cache.ask.json: asset-source own-install ("KISS for now; a feature to streamline it may come later") and content-reach per-server. Tasks 4 and 5 are free of the owner; under the tandem drive (CLAUDE.local.md) they run in the depth slot, pulled by the milestone's handshake criterion.
- [ ] The owner answers DESIGN.md's calls asset-source and content-reach (sheet `drive-calls/2026-12-09-cache.ask.json`); a review of DESIGN.md after the answers are folded in
- [x] 1. one-load
- [x] 2. asset-packs
- [x] 3. content-block
- [ ] 4. content-cache (content-reach for the layout)
- [ ] 5. content-fetch (asset-source for the missing asset pack)
- [ ] Slice close: evidence per criterion, the perf lines, the amendments harvested

## Children

### 1. one-load: shared content loaded, validated and identified by construction (DESIGN part 1)
Changes:
- `core/src/content/mod.rs`: `Scope` and its markers go; `Local: Content` with `load`; `Identified: Content` with
  `feed_tunable` (moved from `core/src/identity.rs`'s bound) and `Structural: Identified` with `feed_structural`.
  The two base-set tests go.
- New `core/src/content/shared.rs`: the payload, `MAX_SHARED_CONTENT_BYTES`, `SharedContent::{from_payload, load,
  payload}` with the shared cross-file rules (worldgen roles against blocks, models against the asset packs, dolls
  entries against kinds); `ServerLocal`, `ClientLocal` and `validate_folder` with the local rules (habitus against
  the tick, the client's build block and crowd kind, the UI script, the client-server subscription rule).
  `WorldContent` goes; its users (tests' `test_world`, `server/src/block.rs`) take `SharedContent`.
- `core/src/content/dolls.rs`: `DollsContent` is `Identified` (not `Structural`), a field of `SharedContent`.
- `core/src/identity.rs`: `MorkContentIdentity::of(&SharedContent)`, destructured without `..`; D-SVTM's test keyed
  on `impl Structural for`. (As built: load membership and the private shared parse are held by the type system,
  `Content::Kind`, `InLoad` and `shared.rs`'s private `parse`, not by source tests; DESIGN.md part 1.)
- `core/src/protocol.rs`: `PROTOCOL_SOURCES` gains `content/shared.rs`, `identity.rs` and every `Identified`
  type's source; a source test holds that every file with `impl Identified for` or `impl Structural for` is one.
- `core/src/announcement.rs`: `of_this_build(&SharedContent)`.
- `core/src/actors/manifest.rs`: `kinds(&SharedContent)` judges doll coverage; `kind_files` builds on it;
  `resolve` stops checking the listed packs. `RoleMap` gets private fields and `serde(try_from)`;
  `kind_files`' and `core/src/actors/doll.rs#read_clips`' validation calls go.
- Callers: `tools/content/src/lib.rs#validate` is `validate_folder`; `server/src/main.rs#options`,
  `capi/src/settings.rs#MorkSettings::load`, `capi/src/actors.rs#kind_files`, `tools/assets/src/main.rs#fetch`
  (now with `dolls.json`) and `server/tests/support/mod.rs` load through the one load.
Holds: the full identity changes in value once (dolls join it), as does the protocol digest; every peer's alike, so
no join of one build breaks. No C API change.
Shown by: the source tests; a test that a set breaking each moved cross-file rule fails `validate_folder` with the
rule's message; a test that a mob with a dolls entry and a doll without one fail `Manifest::kinds`; a test that a
`RoleMap` that does not validate does not parse; a payload round trip (`from_payload(payload())`); CI green.
Perf: start-up content reads, once where twice: the client's `content-footprint` and `content-load` marks and the
server's start, before and after, on the reference machine.

### 2. asset-packs: a sorted set of digests (DESIGN part 2)
Changes:
- `core/src/content/assets.rs`: `asset_packs: BTreeMap<String, String>`, name to digest, and `manifest`; the feeds
  full only (asset packs count as tuning: `Identified` not `Structural`, `assets.rs` out of `STRUCTURAL_SOURCES`);
  `content::validate_sha256`.
- `content/shared/assets.libsonnet` imports `assets/skelly-release.json` for the tag and the digests.
- `tools/assets/src/pin.rs`: `validate_sha256` in place of `is_lower_hex(…, 64)`; `agrees_with` compares digests.
- The stamp's format moves from `tools/assets/src/unpack.rs` into the core; the content load
  (`capi/src/actors.rs`) compares the stamp with `assets.json` and fails, naming the pack and its digest, on a
  missing pack, one at another digest or another manifest.
- `core/src/announcement.rs`: names in sorted order.
Holds: identity values change once; every peer's alike.
Shown by: the reorder test (two `assets.json` texts, packs in different orders, equal identities and announced
names); a digest test shared by content and pin; load tests with a pack missing, one at another digest and another
manifest; an edit to `assets.rs` moves no structural schema digest (D-SVTM's test); CI green.
Perf: the stamp read, one small file per load, inside the `content-load` mark; one line if it does not show.

### 3. content-block: the rest of the peer-shared content in the block (DESIGN part 3)
Changes:
- `capi/src/actors.rs`, `capi/src/state.rs`: the held content record holds the palette, block colours, worldgen,
  the habitus table, the identity and the client's resolved build block and crowd kind, besides the kinds, all
  placed in the content block; the footprint counts them and is judged against `content_block_budget_kib`. A
  null `assets_dir` holds no kinds. Footprint and load set an out `MorkDecline` per DESIGN part 3's table.
  `begin_session` reads the palette and worldgen from the held content; session footprint without held content is
  `BadState`; release is `BadState` while any session is open; connect with no content held is `BadState`.
- `MorkConfig` loses `blocks`, `worldgen`, `habitus`, `local`; `MorkSettings` loses those, `place_block`,
  `actor_kind` and `view.block_colours`. New `mork_core_content(core)` returns the borrowed `MorkContent`.
  `core/src/net/client.rs` judges the announcement against the held identity. `client.json` gains
  `content_block_budget_kib`. `MorkDecline` gains its `None`.
- `client/src/launch.c`, `launch.h`, `window_main.c`, `headless_main.c`, `visit.c`, `actors_scene.c`,
  `actors_scene.h`, `terrain.c`, `dig.c`: the client loads its content block from its `--content` folder at start,
  before it connects, and reads the palette's colours, its habitus and its build block from `mork_core_content`. It
  passes a null asset folder when it cannot draw actors or the default `assets` folder is missing (printing
  "actors: left out"); a missing `--assets` folder fails the start.
- `capi/tests/c_api.rs`; the module comment of `capi/src/actors.rs` says what the block holds now.
Holds: a client still plays only its own content; every scenario test passes unchanged in meaning.
Shown by: the C API allocation test (content footprint, load and release: no net heap); tests that release is
`BadState` during a session without actors, that a session footprint and a connect without content are `BadState`,
that a null asset folder holds no kinds, and that each failure sets its `MorkDecline`; the C client's own tests and
shots; CI green on both jobs.
Perf: the content block's and the process block's bytes, before and after, on the reference machine.
As measured on the reference machine, `frame`, two interleaved runs a side, main 9e68bb34 against 2e2c8ecd: content
block 2658880 → 2662976 bytes (+4096, the held record), process block 905152 → 904896 (−256), both the same in every
run; content-load 10.99 → 10.85 ms, frame thread CPU 1490.5 → 1486.5 us, connect-to-playable 3358.7 → 3358.2 ms
(means); content-footprint 14.81 → 19.11 ms, higher in each tip run (18.8, 19.4, and 35.1 in an earlier pair) than in
each of main's (16.2, 13.4, 13.1), most likely the heap's first touch moved into the footprint, which now runs before
the world opens (supported by phase timings on the build host; launch-to-first-frame 250.0 → 236.6 ms). Unmeasured:
the split on the reference machine (backlog).

### 4. content-cache: the cache, filled from the client's own folder (DESIGN part 4, the cache)
Changes:
- `core/src/folders.rs#cache_folder`: `%LOCALAPPDATA%\mork` on Windows, with its test.
- New `core/src/content/cache.rs`: the entry's name and owner level (per content-reach), placing by one rename, loading by
  identity (verified; a mismatch removes the entry), the bound by modification time and the partial-file rule.
- `capi`: `MorkConfig::cache_dir`; `mork_core_cache_folder`; `mork_core_content_cache_folder`; content footprint
  and load by identity, reading the shared content from the entry.
- `core/src/identity.rs`'s doc: `structural` keys saves and is what a world's data caches are checked against; the
  content cache is keyed by `full`; the content identity is a check between honest peers, not proof against a
  hostile one.
- `client.json`: `content_cache_entries`. The C client: `--cache`, failing to start without a cache folder; it seeds
  the cache from its `--content` folder at start and loads by identity; the crowd and doll close-up scenes too.
- Handoff from task 3: `client.json` is read from the `--content` folder by both `mork_core_settings` and the
  content load, as task 3 left it; parting the cache from the client's own content, task 4 says which folder each
  reads.
Holds: a client still plays only its own content, now through the cache. `MORK_API_DIGEST` moves.
Shown by: tests of placing and loading by identity, of a changed entry removed at load, of the eviction bound (the
oldest by modification time, a young partial file kept, a load refreshing an entry's time), of two placings of one
key, of the closed fetch's half (an entry holds only `SharedContent`'s files; local files come from the client's
folder), and of the Windows cache folder; CI green on both jobs.
Perf: start time with the seeding placing; the parses at start (seed, footprint, load) in the client's marks.

### 5. content-fetch: the join's content stage (DESIGN part 4, the fetch, and part 5)
Changes:
- `core/src/protocol.rs`: `ContentWant`, the `SharedContent` message (`trailing_len` bounded by
  `MAX_SHARED_CONTENT_BYTES`, read in place); `Decline` retires `StructuralContent` and `FullContent`, appends
  `ContentMismatch` (task 3 appended `AssetPackMissing` and `ContentUnusable`); `index` goes, the text table indexed
  by code. `MorkAnnouncement` loses `asset_packs` and `block_kinds`; `disagreement` judges protocol and worldgen only.
  `content/local/declines.libsonnet` words it.
- `core/src/net/client.rs#join`: the content stage, the fetch in the join's scratch on the net thread, verified and
  placed there, freed before Join; `core/src/session.rs` reads the palette from the held content.
- `server/src/session.rs#join`: answers `ContentWant` from its block, counts the content it sent, holds no seat
  before Join; `server.json`'s `content_patience_ms` and `max_joining`; the server's block holds the payload.
- `capi`: `mork_core_join`, `mork_core_decline_join`, the `AwaitingContent` connection state.
- The C client: connect, wait for `AwaitingContent`, release and load by identity, join or decline with the load's
  `MorkDecline`.
- The missing asset pack's path per asset-source (recommended own-install: decline with `AssetPackMissing`).
Shown by: the scenario tests of DESIGN part 5 (fetch, refetch, another server's content, seeded, refusal, unusable,
missing asset pack, no asset folder, closed fetch, a client that never joins, a second `ContentWant`, a payload past
the bound, a full server while another fetches, two clients placing one entry, allocation on both ends); C API tests
of the join before content and of a decline from the client; CI green on both jobs.
Perf: join time, cached and with a fetch; bytes sent per fetch; the server block's growth; the three parses of a
fetched entry (verification, footprint, load); measured on the reference machine through `mise run deploy`.

## Verification
- Criterion 1 (refetch and refusal): task 5's scenario tests, named in Evidence with the CI run.
- Criterion 2 (everything shared in the block, no net heap): task 3's footprint and allocation tests, and
  `MorkConfig`'s and `MorkSettings`' fields in the generated header.
- Criterion 3 (one load, by construction): task 1's `compile_fail` doc tests (a file of no kind, of no load's
  field, of both) and `shared.rs`'s private `parse`, which leaves no other code a way to parse a shared file; and
  `validate_folder`'s callers.
- Criterion 4 (doll coverage at one stage, a role map validated once): task 1's `Manifest::kinds` and `RoleMap`
  tests; a grep for `.validate()` on a role map or dolls outside parse finds none.
- Criterion 5 (sorted set, digests in the identity, reorder): task 2's tests.
- Criterion 6 (the missing asset pack): the owner's answer to asset-source in Log, and task 5's scenario test.
- Perf: each child's line above, gathered at slice close.
