# Plan

Each task is a child unit on its own branch (`task/<name>`), validated on GitHub Actions, and leaves main a game two
players can play. Order: 1, 2, 3, 4, 5, one after another: 2 before 3 because both rewrite `capi/src/actors.rs`'s
load, 4 needs 3's block and 5 needs 4's cache. DESIGN.md's part for each says what and why; this says what each
changes, how it is shown, and its perf line (D-N7G7P7MV55V2NHX2).

## Steps

Owner gates: answered 2026-12-09 on drive-calls/2026-12-09-cache.ask.json: asset-source own-install ("KISS for now; a feature to streamline it may come later") and content-reach per-server, folded into DESIGN.md on 2026-12-10 ("The owner's answers"). Tasks 4 and 5 are free of the owner; under the tandem drive (CLAUDE.local.md) they run in the depth slot, pulled by the milestone's handshake criterion.
- [x] The owner answers DESIGN.md's calls asset-source and content-reach (sheet `drive-calls/2026-12-09-cache.ask.json`, 2026-12-09), folded into DESIGN.md and this plan (2026-12-10)
- [x] A review of DESIGN.md after the answers are folded in (the lead, through pi; done 2026-12-10, STATE.md Log)
- [x] 1. one-load
- [x] 2. asset-packs
- [x] 3. content-block
- [x] 4. content-cache (per-server layout): merged at 694ac49c (CI 48464133393)
- [x] 5. content-fetch (own-install: a missing asset pack declines; started from main once task/decline-detail, U-AOFUG2QT6VNTECGN, was merged, whose mechanism logs its failures' detail): merged at 98427bad (CI 48511617673); the owner's hello-patience answered one-setting on drive-calls/2026-12-10-spawn-fetch (D-KYR4DJWGXA6T6D4N accepted)
- [x] Slice close: evidence per criterion, the perf lines, the amendments harvested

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
- `core/src/folders.rs#cache_folder`: `%LOCALAPPDATA%\mork` on Windows, tested beside
  `the_player_folder_is_under_appdata`; the module doc names the client's content cache among its users.
- New `core/src/content/cache.rs`: an entry's path, `<cache>/content/<owner>/<full digest hex>.<protocol digest
  hex>`, whose owner is `install` or a server's fingerprint in 64 lowercase hex digits (content-reach: per-server);
  placing only a payload the one load verified as its key, through a temporary file of its own,
  `<name>.partial-<process id>-<n>` with a per-process counter, created exclusively, closed, then renamed onto its
  name, and on failure only that file removed; finding an identity under `install` and under one given server's
  fingerprint, never another server's, and saying which origin it found; loading an entry by its size first
  (refused past `MAX_SHARED_CONTENT_BYTES` before allocating, read to at most that plus one byte), then through
  `SharedContent::from_payload`, comparing its identity and removing an entry too large or not its key; the bound,
  enforced after each placing by one scan holding the newest `content_cache_entries` entries in a fixed heap and
  removing each that falls out, strict for a placing alone and eventual for overlapping ones (DESIGN part 4,
  "Bounded"), partial files not counted, those older than an hour removed, emptied owner folders removed, a
  removal that fails logged and the placing kept; a load setting an entry's modification time.
- `core/src/content/client.rs`, `content/local/client.libsonnet`: `client.json` gains `content_cache_entries`, held
  to a mechanism bound with a floor of 4.
- `core/src/identity.rs`'s doc: `structural` keys saves and is what a world's data caches are checked against; the
  content cache is keyed by `full`, each server's content apart; the content identity is a check between honest
  peers, not proof against a hostile one.
- `capi`: `MorkConfig::cache_dir`, read once at init; `mork_core_cache_folder(out, capacity)`, as
  `mork_core_player_folder`; `mork_core_content_seed(core, content_dir, out_identity)`, which loads the folder's
  shared content through the one load and places it as an `install` entry, replacing one of that identity, and
  fails with the code of `StartFailure::CacheUnusable` when the cache cannot be written;
  `mork_core_content_footprint` and `_content_load` take the core and an identity besides `content_dir` and
  `assets_dir`, and `capi/src/actors.rs#ContentFiles::read` reads the shared content from the identity's entry and
  `client.json` from `content_dir`; the held record (`capi/src/actors.rs#Held`) keeps the entry's origin,
  `install` or a server's fingerprint. An entry missing or no longer its key fails them with `MorkDecline_None`
  (DESIGN part 3's table). `MORK_API_DIGEST` moves.
- `core/src/content/start_failures.rs`, `content/local/start_failures.libsonnet`: `CacheUnusable` and its
  `cache_unusable` text, with the folder and the system's error in the client's log.
- The C client (`client/src/launch.c`, `launch.h`, `window_main.c`, `headless_main.c`): `--cache`, else
  `mork_core_cache_folder`, failing to start without one ("give one with --cache"); `host_load_content` seeds the
  cache from `--content`, timed by a new `content-seed` mark (placing and pruning included), and loads by the seeded
  identity, still before connecting; a seed that cannot write the cache is the start failure `CacheUnusable`, on the
  not-started screen.
- `server/tests/support/mod.rs`: the scripted client gets a cache folder of its own per test.
- The handoff from task 3 settled (DESIGN part 4, "Loaded one way"): `client.json` and the other local files are
  read from `content_dir` alone, by `mork_core_load_settings` and the content load; the cache holds shared content
  only.
Holds: a client still plays only its own content, now through the cache; the server is unchanged.
Shown by: core tests of placing and loading by identity, of an entry changed on disk removed at load, of the
eviction bound (the oldest by modification time over every owner, a young partial file kept and an old one removed,
an emptied owner's folder removed, a load refreshing an entry's time), of placings at capacity together, from
threads of one process and from two processes (each leaves a whole entry; the count within the bound plus the
overlapping placings, then at the bound after one more placing alone), of more young partial files than the bound,
of an oversized entry refused by its size, of a removal that fails (a read-only owner folder: the placing kept, the
log naming the file), of two placings of one key in one process using two temporary files, of owners kept apart
(an entry under one server's fingerprint not found for another, an `install` entry found for any), of an entry
holding only `SharedContent`'s files while local files come from the client's folder, and of the Windows cache
folder; C API tests of seeding, of a seed into an unwritable cache failing with `CacheUnusable` and its log, of
footprint and load by identity, of a missing entry failing with `MorkDecline_None`, and of no net heap across seed,
footprint, load and release (`server/tests/allocation.rs`); the C client's own tests and shots; CI green on both
jobs.
Perf: the new `content-seed` mark and launch-to-first-frame, each with an empty cache and with a cache at
`content_cache_entries` (the pruning scan); the parses at start in the `content-seed`, `content-footprint` and
`content-load` marks, before and after, on the reference machine through `mise run deploy`.

### 5. content-fetch: the join's content stage (DESIGN part 4, the fetch, and part 5)
Changes:
- `core/src/protocol.rs`: `Tag::ContentWant` and `Tag::SharedContent` (a fixed body of the payload's length,
  `trailing_len` bounded by `MAX_SHARED_CONTENT_BYTES`, read in place); `Decline` retires `StructuralContent` and
  `FullContent`, their codes left unused, and appends `ContentMismatch`; `Decline::index` computes a reason's place
  in `all()` for `server/src/stats.rs`. `MorkAnnouncement` (`core/src/announcement.rs`) loses `asset_packs`,
  `asset_pack_count` and `block_kinds`, with `MORK_MAX_ASSET_PACKS` and `MORK_ASSET_PACK_NAME_BYTES`;
  `disagreement` judges protocol and worldgen only; `of_this_core` takes no content.
- `core/src/content/declines.rs`, `content/local/declines.libsonnet`: `structural_content` and `full_content` go,
  `content_mismatch` comes; `capi/src/settings.rs`: `MORK_DECLINE_TEXTS` is the highest code plus one, retired
  codes with empty texts; `capi/src/state.rs#MorkDecline` follows `Decline`.
- `core/src/net/client.rs#join`: after Announce, the content stage: the cache's entry of the announced full digest
  under this server's fingerprint or `install`, verified, else `ContentWant`, the payload read into the join's
  scratch, verified through the one load and placed under the server's fingerprint, freed before Join; declines
  `ContentUnusable` and `ContentMismatch`, and ends a join whose placing fails as `MorkFailure::Cache`; the
  `AwaitingContent` state until the API thread joins or declines, or a disconnect gives the join up.
  `Command::Connect` carries no identity.
- The failures' detail (DESIGN part 4, "What each new failure tells the player and the log"): through
  task/decline-detail's mechanism (U-AOFUG2QT6VNTECGN), which task 5 starts from once it is on main; the one load's
  error for `ContentUnusable`, both identities for `ContentMismatch`, the pack and both digests for
  `AssetPackMissing`, the folder and the system's error for `MorkFailure::Cache`. No logging path of task 5's own.
  The detail a decline sends is the core's, kept from the load apart from its `why` (which names the client's
  paths, `capi/src/actors.rs#kind_files`) and sent by `mork_core_decline_join`; the C client passes only the
  `MorkDecline`. Tests read the detail from both logs and check the server's log holds no client path
  (B-OJRN6UC4H47BCUOS, absorbed here).
- `core/src/net/mod.rs#MorkFailure`: `Cache`; `content/ui/base.luau`: its own stage and plain words, as for the
  known servers file (`client/src/ui_window.c`, `ui_view_model.h`).
- `core/src/session.rs#Session::init`: the palette's kinds come from the held content, not the announcement.
- `server/src/main.rs#options`, `server/src/block.rs#Shared`: the payload of `SharedContent::load` is kept in the
  block, beside `ServerOptions`, which stays `Copy`; `server/src/session.rs#join` answers `ContentWant` from it,
  once a connection, holding no seat before Join; `server/src/stats.rs` counts the content sent and its bytes.
- `core/src/content/server.rs`, `content/local/server.libsonnet`: `content_patience_ms` (1 000 to 120 000 ms), from
  Announce to Join or Declined, and `capacity.joins_in_flight`, the connections joining at once. (As built, a place
  is held from the connection's arrival, and the patience bounds the hello too: D-KYR4DJWGXA6T6D4N.)
- `capi`: the `AwaitingContent` connection state and the view's `held_content_matches` (the held content is the
  announced identity from `install` or this server's fingerprint); `mork_core_join(core)`, `BadState` unless the
  held content matches by identity and origin; `mork_core_decline_join(core, decline)`; `mork_core_connect` needs
  no held content, and `mork_core_content_release` no longer refuses during `Connecting` or `Closing`, keeping its
  refusal while a session is open or `Ending` (DESIGN part 4, "Connect needs no content"). `MORK_API_DIGEST` moves.
- The C client (`client/src/visit.c`, `window_main.c`, `launch.c`, `headless_main.c`): connect; in
  `AwaitingContent`, when `held_content_matches` is 0, release the block and load by the announced identity, then
  prepare what depends on content alone (the actors' meshes, the palette's colours), and join, or decline with the
  load's `MorkDecline`; on `Connected`, after Welcome, size and begin the session and open the world in it, as
  today; the announcement's log line names the build and the full digest.
- The missing asset pack (asset-source: own-install): a load failing with `AssetPackMissing` declines the join
  with it, through `mork_core_decline_join`; no asset pack is fetched.
- `server/tests/support/mod.rs`: the scripted client and server speak the content stage.
Holds: a client joins a server of other content, fetching it once per server; a server never sends asset packs or
local files.
Shown by: the scenario tests of DESIGN part 5 (fetch, refetch, another server's content, seeded, per server and
per server with a forged identity, both without a restart, refusal, unusable, missing asset pack, cache unusable,
leaving while the content stage waits, no asset folder, closed fetch, a client that never joins, a second
`ContentWant`, a payload past the bound, a full server while another fetches, two clients placing one entry,
allocation on both ends), the refusal, unusable, missing asset pack and cache unusable ones reading the client's
log; the decline-text test (every live code has a text, every retired one none); C API tests of a join before
content is held and with another server's content of the announced identity, a decline from the client, a connect
with no content held, a release during `Connecting` and during `Closing` with no session, and a release refused
throughout `Ending`; the C client's own tests and shots; CI green on both jobs.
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
- Criterion 6 (the missing asset pack): the owner's answer, own-install, in STATE.md's Log (2026-12-09) and
  DESIGN.md's "The owner's answers", and task 5's missing asset pack scenario test.
- Perf: each child's line above, gathered at slice close.
