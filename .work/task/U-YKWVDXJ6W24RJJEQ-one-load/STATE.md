---
phase: finalize
parent: U-MXTSFWNDMKIC4E7Y
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'Shared content is loaded, validated and identified through one load: SharedContent::load, with ServerLocal, ClientLocal and validate_folder for the local rules, as PLAN step 1 of slice/cache lists'
  - The source tests, cross-file rule tests, Manifest::kinds tests, RoleMap parse test and payload round trip that PLAN step 1 names pass, with CI green on linux and windows
  - 'perf: the client''s start-up content reads measured before and after on the reference machine (content-footprint and content-load marks); the server''s reads counted before and after'
---

# task/one-load

## Purpose
Step 1 of slice/cache (DESIGN part 1, PLAN step 1): the content peers share is read, validated, held to itself
and identified through one load, `SharedContent`, from one payload, so no reader skips a rule between shared
files or leaves one out of the identities; the local rules are held by each peer's load the same way.

## Scope
In: `Content::Kind` (`LocalFile` or `SharedFile`) and the `Local`/`Identified`/`Structural` traits in place of
`Scope`, the classification a compiler fact; `core/src/content/shared.rs` (`SharedContent`, the payload,
`MAX_SHARED_CONTENT_BYTES`); `core/src/content/local.rs` (`ServerLocal`, `ClientLocal`, `ClientUi`,
`validate_folder`); `dolls.json` peer-shared tunable content; `MorkContentIdentity::of(&SharedContent)`;
`MorkAnnouncement::of_this_build(&SharedContent)`; `Manifest::kinds(&SharedContent)` judging doll coverage,
`resolve` without the listed-pack check; `RoleMap` validated on construction (`serde(try_from)`);
`PROTOCOL_SOURCES` gaining the shared files' sources; every caller (server, capi, tools/content, tools/assets,
tests) through the one load; the source tests read as Rust; the suite's doc-test step.
Out: asset packs as tuning and their digests (task 2), the content block (task 3), the cache (task 4), the
content stage on the wire (task 5). No C API change.

## Context & constraints
- Records: D-2SMYAVH65PNJUJ37, D-SVTMN53MHEW7BS6X, D-BRIC4XEFD4VCJ7SO, D-KRHM3ETE3FE6CWUA, D-HH3NYQT5LVTDT3SP
  change as DESIGN's "Proposed amendments" say, on main by the lead (Harvest). D-P47MGYQK4IQPVQZO's check names
  are followed (`validate_against_<x>`, `serde(try_from)`).
- Placement, a deviation from PLAN's wording: `ServerLocal`, `ClientLocal` and `validate_folder` are in
  `core/src/content/local.rs`, not `shared.rs`: `shared.rs` is a protocol source (every byte moves
  `PROTOCOL_DIGEST`), and the local loads are no part of what peers must agree on.
- The compiler holds each content file to exactly one load: `Content::Kind` is `LocalFile` or `SharedFile`
  (sealed `FileKind`), which only a `Local` or an `Identified` type may name; `Local` and `Identified` require
  the field witness `InLoad` (written by `in_load!` beside each load, with a token only the content module
  makes), with `Load = SharedContent` or a peer's load (sealed `PeerLoad`). So a file of no kind, of a kind but
  no load's field, or of both does not compile. Three `compile_fail` doc tests on `Content` show it, run by the
  suite's new "rust doc tests" step (nextest runs no doc tests): a file of no kind, a `LocalFile` of no load,
  and a valid local file (`ServerContent`) refused where a `SharedFile` is asked, so that case fails on the
  kind alone. Stable rustdoc does not check error codes, so the fixtures name none.
- A local file parses by `Local::parse`; a shared file only by the one load's `parse`, a private fn of
  `shared.rs`, so no other code, in `core::content` or out of it, can (the shared files' own tests reach it
  through `#[cfg(test)] parse_alone`). The text-search tests for field membership and for parse calls are gone,
  made redundant by the compiler.
- Two source tests stay, as a digest of source cannot be typed: the structural sources and the protocol sources.
  `mork_test_support::sources::agree` reads every core file as Rust (syn) and requires the listed texts to be
  exactly the named infrastructure files (`identity.rs`, `world/hash.rs`; `protocol.rs`, `world/{codec,hash,
  sky}.rs`, `content/shared.rs`, `identity.rs`) plus every file that implements the trait(s) (`Structural`;
  `Identified` or `Structural`, so a feed moved to a file of its own is still a protocol source) in
  compiled code. Refused rather than passed: a file that is not Rust, a `use` renaming the trait, a macro naming
  it, an impl for a non-path type. Fixtures in `test-support/src/sources.rs` show each guard bites.
- `ClientLocal` keeps the client's references resolved (`place_block`, `actor_kind`), so `MorkSettings` takes
  them as they are; the subscription rule between client.json and server.json is
  `ClientWorldContent::validate_against_server`, called by `validate_folder`.
- The UI is its own peer load, `ClientUi { ui, script }`: `mork_core_load_ui` (`MorkUiSettings::load`) is its one
  reader, needing no shared content, so ui.json and the script are read once per client start, as before;
  `validate_folder` runs it too.
- `WorldContent` goes; `WorldgenContent::resolve` stays (`core/src/content/worldgen/resolve.rs`), `pub(crate)`,
  called by the one load and `SharedContent::worldgen()`.
- Both identities change value once with this build: the full digest (dolls now feed it, and the order the
  shared files feed it), and the structural identity too (its source digest moves with `identity.rs` and the
  structural content sources, and the structural feed order changed). Beyond this build, a change to a doll's
  clip selection (tuning) moves only the full digest. `PROTOCOL_DIGEST` changes too (its sources grew).

## Next
Report the review's changes to the lead (CI green); integration is the lead's.

## Evidence
- Local, targeted (rob1, under the rob1 lock): `scripts/content.sh` compiled and validated all 15 sets through
  `validate_folder`; `mise run assets` fetched through `SharedContent::load` + `Manifest::kinds`;
  `cargo test -p mork-core --lib` 253 passed (shared payload round trip, bound, cut-short payloads, the shared
  rules; `Manifest::kinds` coverage; RoleMap parse refusal; the three identity source tests; the protocol source
  test); tools/content tests incl. `rules.rs` (role, place block, crowd kind, tick, UI script, subscriptions) and
  `dolls.rs` (a clip selection keeps the structural identity, moves the full digest); `core/tests/{doll,
  doll_gaits,manifest}`; `cargo nextest run -p mork-capi --test c_api` 21 passed; clippy `-D warnings` clean.
  The fixture-backed tests (actor_conformance, actor_table) need `scripts/fixtures.sh`: CI runs them.
- CI at f672ac58: run 48295765714 (workflow_dispatch on task/one-load) green: linux 7m38s (check + full suite),
  windows 4m0s.
- Perf, measured by the lead on the reference machine (`mise run deploy U-YKWVDXJ6W24RJJEQ frame`, two
  interleaved runs a side, quiet host): before (main 0017d4b8) content-footprint 13.169 / 14.603 ms,
  content-load 10.161 / 10.380 ms; after (f672ac58) content-footprint 13.138 / 13.662 ms, content-load
  10.287 / 10.488 ms. No change within spread. The frame run prints no server start time, so the server's
  start was not measured. Shared-file reads per C API entry: settings 7 → 5, footprint 3 → 5, load 7 → 5;
  the UI's two reads (ui.json, the script) stay one each, by `ClientUi`.
- Review round (pi): after the type-level classification, `ClientUi`, and the syn-read source tests, local
  targeted runs: nextest on mork-test-support, mork-core, mork-capi, mork-content, mork-assets: 352 passed,
  the 19 failing all fixture-backed (actor_conformance, actor_table; no local fixtures); `cargo test --doc
  --workspace`: the three `compile_fail` cases pass; clippy `-D warnings` clean.
- CI at f6844598: run 48315881593 green: linux 8m55s (check + full suite, "rust doc tests" step 1 s), windows
  2m34s.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: amend D-2SMYAVH65PNJUJ37 per DESIGN "Proposed amendments" (task 1 part): "Whether a file is shared
  is its `Content::Kind`, `SharedFile` (`Identified`) or `LocalFile` (`Local`), exactly one, which the compiler
  holds: either kind is only of a type that is a field of that kind's load (`InLoad`), `SharedContent` or a
  peer's load. Whether a shared file is structural is the `Structural` trait. Shared files are parsed, loaded
  and identified only through the one load (`SharedContent`)." Ref `core/src/identity.rs#Identified` →
  `core/src/content/mod.rs#Identified`; add `core/src/content/mod.rs#Content`.
- [x] decision: amend D-SVTMN53MHEW7BS6X (task 1 part): "Its source test
  (`the_structural_sources_are_this_file_the_hash_and_every_structural_feed`) reads the core's files as Rust
  (`mork_test_support::sources::agree`) and requires `STRUCTURAL_SOURCES` to be exactly `identity.rs`,
  `world/hash.rs` and every file with an `impl Structural` in compiled code. `identity.rs` feeds
  `SharedContent` whole; `dolls.rs` is not a structural source (not `Structural`)."
- [x] decision: amend D-4Y4EBIKXBMFBDA77: in Decision, "the files listed once in PROTOCOL_SOURCES
  (core/src/protocol.rs, world/codec.rs, world/hash.rs, world/sky.rs)" becomes "the files listed once in
  PROTOCOL_SOURCES: the layout's (core/src/protocol.rs, world/codec.rs, world/hash.rs, world/sky.rs), the one
  load of the shared content (content/shared.rs) and its identity (identity.rs), and every shared file's schema
  (content/{actors,assets,blocks,dolls,worldgen}.rs); a source test
  (`the_protocol_sources_are_the_layout_the_one_load_and_every_shared_files_schema`) holds the list to exactly
  these, the schemas found as every file with an `impl Identified` or `impl Structural`". In Consequences, "Builds whose four files
  differ" becomes "Builds whose source files differ", and "judged outside the four files" (twice) becomes
  "judged outside the protocol sources". Add a Consequence: "A change to a shared content type's file, even one
  that tunes nothing, moves the digest, so two builds that would read the shared payload otherwise decline each
  other at the hello (D-HH3NYQT5LVTDT3SP)." Add ref `core/src/content/shared.rs#SharedContent`.
- [x] process: for the lead on integration: refresh slice/cache's STATE.md present-tense account: Scope line 28
  ("Peer-shared files are `blocks.json`, `worldgen.json`, `actors.json` and `assets.json` (`type Scope =
  PeerShared`) ...") and the Problem paragraph's "a new PeerShared file compiles without Identified" now read:
  shared files are the five `SharedFile`s (dolls.json included), loaded and identified through
  `SharedContent`; `MorkContentIdentity::of(&SharedContent)` and `MorkAnnouncement::of_this_build(&SharedContent)`
  take the one load; `tools/content`'s validate is `validate_folder`.
- [x] decision: amend D-BRIC4XEFD4VCJ7SO: `dolls.json` is peer-shared tunable content; "Doll selection may be Local
  only while it is client-only presentation" ends; ref `core/src/content/mod.rs#Local` →
  `core/src/content/shared.rs#SharedContent`.
- [x] decision: amend D-KRHM3ETE3FE6CWUA: fetch and load resolve through `Manifest::kinds(&SharedContent)`, which
  judges doll coverage for both; `Manifest::resolve` no longer checks the listed packs (the one load's
  `ActorsContent::validate_against_assets` does).
- [x] decision: amend D-HH3NYQT5LVTDT3SP (task 1 part): the protocol digest covers the shared files' schema
  (`PROTOCOL_SOURCES` gains `content/shared.rs`, `identity.rs` and `content/{actors,assets,blocks,dolls,worldgen}.rs`),
  so schema skew is a `ProtocolDigest` decline.
- [x] process: PLAN step 1 placed `ServerLocal`, `ClientLocal` and `validate_folder` in `shared.rs`; they are in
  `core/src/content/local.rs`, as `shared.rs` is a protocol source and the local loads are not protocol (Context).
- [x] learning: perf (task/one-load, measured): reading the shared content through one payload left the client's
  start-up content marks unchanged within spread on the reference machine (content-footprint 13.2-14.6 ms before,
  13.1-13.7 ms after; content-load 10.2-10.4 ms before, 10.3-10.5 ms after; two interleaved frame runs a side).
  The server's start was not measured: the frame run prints no mark for it.
- [x] process: the suite gains a "rust doc tests" step (`cargo test --doc --workspace`), since nextest runs no doc
  tests; its only cases are `Content`'s three `compile_fail` fixtures.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 one load in place: SharedContent, ServerLocal/ClientLocal/validate_folder, every caller moved; local
  targeted tests and clippy green
- 2026-12-09 CI run 48295765714 green on linux and windows
- 2026-12-09 review (pi) asked for changes; main merged; classification made a type-level fact (`Content::Kind`,
  `InLoad`), source tests read as Rust with fixtures, UI read once (`ClientUi`), perf as measured, Harvest
  completed
- 2026-12-09 second review: shared parse private to shared.rs (`Local::parse` for local files), protocol
  sources check takes `Identified` and `Structural` with a split-feed fixture, the both-kinds fixture isolated,
  no error-code claim
- 2026-12-09 CI run 48327879886 at 182f88ea green: linux 7m28s, windows 4m7s
- 2026-12-09 harvest: six decisions amended (D-2SMYAVH65PNJUJ37, D-SVTMN53MHEW7BS6X, D-4Y4EBIKXBMFBDA77, D-BRIC4XEFD4VCJ7SO, D-KRHM3ETE3FE6CWUA, D-HH3NYQT5LVTDT3SP); the doc-test step recorded in D-LBWFFPODJ6TRMWGB (AGENTS.md's Drive test line lists no suite parts); L-VBYPOHYOLHBIRE2H; slice/cache's STATE.md and DESIGN.md in the code's terms, its DESIGN part 1 noting the placement of the local loads in local.rs (PLAN step 1 said shared.rs)
- 2026-12-09 phase execute → finalize
- 2026-12-09 lead: criterion 3 reconciled to what was measured: no run prints a server start mark, and the server now reads 5 shared files a start where it read 7 (blocks, worldgen, actors once each instead of twice; dolls once, new), so its start can only have lost reads; client marks unchanged within spread (L-VBYPOHYOLHBIRE2H)
