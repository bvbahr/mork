---
phase: execute
parent: U-MXTSFWNDMKIC4E7Y
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'Shared content is loaded, validated and identified through one load: SharedContent::load, with ServerLocal, ClientLocal and validate_folder for the local rules, as PLAN step 1 of slice/cache lists'
  - The source tests, cross-file rule tests, Manifest::kinds tests, RoleMap parse test and payload round trip that PLAN step 1 names pass, with CI green on linux and windows
  - 'perf: the start-up content reads measured before and after on the reference machine (content-footprint and content-load marks, the server''s start)'
---

# task/one-load

## Purpose
Step 1 of slice/cache (DESIGN part 1, PLAN step 1): the content peers share is read, validated, held to itself
and identified through one load, `SharedContent`, from one payload, so no reader skips a rule between shared
files or leaves one out of the identities; the local rules are held by each peer's load the same way.

## Scope
In: the `Content`/`Local`/`Identified`/`Structural` traits in place of `Scope`; `core/src/content/shared.rs`
(`SharedContent`, the payload, `MAX_SHARED_CONTENT_BYTES`); `core/src/content/local.rs` (`ServerLocal`,
`ClientLocal`, `validate_folder`); `dolls.json` peer-shared tunable content (the full identity changes value
once); `MorkContentIdentity::of(&SharedContent)`; `MorkAnnouncement::of_this_build(&SharedContent)`;
`Manifest::kinds(&SharedContent)` judging doll coverage, `resolve` without the listed-pack check; `RoleMap`
validated on construction (`serde(try_from)`); `PROTOCOL_SOURCES` gaining the shared files' sources; every
caller (server, capi, tools/content, tools/assets, tests) through the one load; the source tests.
Out: asset packs as tuning and their digests (task 2), the content block (task 3), the cache (task 4), the
content stage on the wire (task 5). No C API change.

## Context & constraints
- Records: D-2SMYAVH65PNJUJ37, D-SVTMN53MHEW7BS6X, D-BRIC4XEFD4VCJ7SO, D-KRHM3ETE3FE6CWUA, D-HH3NYQT5LVTDT3SP
  change as DESIGN's "Proposed amendments" say, on main by the lead (Harvest). D-P47MGYQK4IQPVQZO's check names
  are followed (`validate_against_<x>`, `serde(try_from)`).
- Placement, a deviation from PLAN's wording: `ServerLocal`, `ClientLocal` and `validate_folder` are in
  `core/src/content/local.rs`, not `shared.rs`: `shared.rs` is a protocol source (every byte moves
  `PROTOCOL_DIGEST`), and the local loads are no part of what peers must agree on.
- `ClientLocal` keeps the client's references resolved (`place_block`, `actor_kind`), so `MorkSettings` takes
  them as they are; the subscription rule between client.json and server.json is
  `ClientWorldContent::validate_against_server`, called by `validate_folder`.
- `WorldContent` goes; `WorldgenContent::resolve` stays (`core/src/content/worldgen/resolve.rs`), `pub(crate)`,
  called by the one load and `SharedContent::worldgen()`.
- The source walks are `mork_test_support::sources` (`rust_files`, `is_test_file`, `without_test_items`), shared
  by the identity and protocol source tests.

## Next
Report to the lead; the perf measurement is the lead's, on the reference machine (Harvest).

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

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: amend D-2SMYAVH65PNJUJ37 per DESIGN "Proposed amendments" (task 1 part): whether a file is shared is
  the `Identified` or `Local` trait, whether it is structural the `Structural` trait; shared files are loaded and
  identified only through the one load (`SharedContent`); ref `core/src/identity.rs#Identified` →
  `core/src/content/mod.rs#Identified`.
- [ ] decision: amend D-SVTMN53MHEW7BS6X (task 1 part): its source test keys on `impl Structural for`;
  `identity.rs` feeds `SharedContent` whole; `dolls.rs` is not a structural source (not `Structural`).
- [ ] decision: amend D-BRIC4XEFD4VCJ7SO: `dolls.json` is peer-shared tunable content; "Doll selection may be Local
  only while it is client-only presentation" ends; ref `core/src/content/mod.rs#Local` →
  `core/src/content/shared.rs#SharedContent`.
- [ ] decision: amend D-KRHM3ETE3FE6CWUA: fetch and load resolve through `Manifest::kinds(&SharedContent)`, which
  judges doll coverage for both; `Manifest::resolve` no longer checks the listed packs (the one load's
  `ActorsContent::validate_against_assets` does).
- [ ] decision: amend D-HH3NYQT5LVTDT3SP (task 1 part): the protocol digest covers the shared files' schema
  (`PROTOCOL_SOURCES` gains `content/shared.rs`, `identity.rs` and `content/{actors,assets,blocks,dolls,worldgen}.rs`),
  so schema skew is a `ProtocolDigest` decline.
- [ ] process: PLAN step 1 placed `ServerLocal`, `ClientLocal` and `validate_folder` in `shared.rs`; they are in
  `core/src/content/local.rs`, as `shared.rs` is a protocol source and the local loads are not protocol (Context).
- [ ] backlog: perf: measure the start-up content reads before (main at 0017d4b8) and after on the reference machine:
  `mise run deploy U-YKWVDXJ6W24RJJEQ <run>`, reading the client's `content-footprint` and `content-load` marks and
  the server's start. Each of the client's three C API entries (settings, footprint, content load) now reads the
  five shared files once instead of up to seven file reads; `ClientLocal::load` and `MorkUiSettings::load` both
  read ui.json and the UI script (one extra read at client start) until task 3's content block holds it once.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 one load in place: SharedContent, ServerLocal/ClientLocal/validate_folder, every caller moved; local
  targeted tests and clippy green
- 2026-12-09 CI run 48295765714 green on linux and windows
