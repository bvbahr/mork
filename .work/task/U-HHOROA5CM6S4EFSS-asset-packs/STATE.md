---
phase: finalize
parent: U-MXTSFWNDMKIC4E7Y
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - assets.json holds asset_packs as a sorted name-to-digest map validated by one content::validate_sha256 shared with tools/assets' pin, and assets is Identified, not Structural
  - the content load compares the unpacked stamp, its format now in the core, with assets.json and fails naming the pack and digest on a missing pack, another digest or another manifest
  - PLAN step 2's tests pass (reorder, shared digest, the three load failures, assets.rs moving no structural schema digest), CI green on linux and windows
  - '''perf: the stamp read inside the content-load mark, measured or stated in one line'''
---

# task/asset-packs

## Purpose
Step 2 of slice/cache (PLAN.md; DESIGN.md part 2): the asset packs become a sorted set of digests that feed the full
identity only, and a client's content load holds its unpacked asset folder to them, naming what it lacks.

## Scope
In: `assets.json` as release, manifest digest and a name-to-digest map compiled from the pin; `content::validate_sha256`
shared with the pin; `AssetsContent` `Identified`, not `Structural`; the stamp's format in the core
(`core/src/actors/stamp.rs`), written by mork-assets and read by the C API's content load; the announcement's names in
sorted order; the decline texts and the client test that follow from asset packs being tuning.
Out: `AssetPackMissing` and the decline at join (task 5); a null asset folder and the C client's `--assets` rule
(task 3); the records' amendments (Harvest, for the lead).

## Context & constraints
- Structural sources are found by `impl Structural` (`mork_test_support::sources::agree`), and `STRUCTURAL_SOURCES` must
  list exactly those: assets leaves it by no longer implementing `Structural`.
- The stamp's text is kept as mork-assets wrote it before, so a folder unpacked then is kept, not unpacked again.
- A content load may use transient heap freed before it returns (D-VJ4AJBXXRDPTBKNA, D-PSG42SGCEEZ762OS): the stamp is
  read, compared and dropped inside the load.

## Next
Done on the branch, CI green; the lead merges it and takes the Harvest.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Commits b5ebf1bb (the change), 6911c636 (`Stamp::validate_against_assets`, D-P47MGYQK4IQPVQZO's names), 73e886e2
  (main merged) and 3a72a092 (the review's fixes). CI `ci.yml` on task/asset-packs: run 48332579529 at b5ebf1bb, run
  48334362015 at 6911c636 and run 48341625292 at 3a72a092, all green on linux and windows.
- Criterion 1: `AssetsContent { release, manifest, asset_packs: BTreeMap<String, String> }`, compiled from the pin
  (`content/shared/assets.libsonnet`); `content::validate_sha256` for content and the pin (`Pin::validate`);
  `impl Identified` only, `STRUCTURAL_SOURCES` without assets.rs. Tests: `a_sha256_is_64_lowercase_hex_digits`,
  `the_manifest_and_every_asset_pack_are_held_to_a_sha256`, `the_pin_and_content_refuse_the_same_digests`,
  `content_and_pin_must_name_the_same_release_manifest_and_asset_packs_at_the_same_digests`,
  `the_pin_equals_what_content_names`; tools/content's identity test: manifest, an added asset pack and a pack's
  digest each keep the structural identity and move the full digest.
- Criterion 2: `core/src/actors/stamp.rs` (`Stamp`, `STAMP_FILE`), written by `mork-assets unpack` in the text it wrote
  before, read by `capi/src/actors.rs#kind_files` for both the content footprint and the load. `STAMP_FILE` has its one
  home there: test-support's `assets::unpacked(stamp_file)` takes it from its callers, and
  `the_scripts_look_for_the_stamp_by_its_name` fails when `scripts/env.sh` spells it otherwise. Tests: the stamp's unit
  tests (format, refusals, the three failures) and
  `an_asset_folder_short_of_the_content_fails_at_measure_and_load_naming_the_asset_pack_and_its_digest`, which for
  each case asserts the exact why of `mork_core_content_footprint` and of `mork_core_content_load` (`BadContent`, no
  content held after it: `mork_core_actor_kinds` is `BadState`): `<folder>: asset pack <name> at <digest> is not
  unpacked`, `... is unpacked at <held>, not at <wanted>` and `<folder>: the manifest is unpacked at <held>, not at
  <wanted>`; the real folder then loads.
- Criterion 3: reorder `asset_packs_written_in_another_order_are_the_same_content` (equal identities and
  announcements, names sorted); shared digest as above; the three load failures as above;
  `an_edit_to_the_assets_schema_moves_no_structural_schema_digest` beside D-SVTM's
  `the_structural_sources_are_this_file_the_hash_and_every_structural_feed`; CI green as above.
- Criterion 4 (perf): `mise run deploy U-HHOROA5CM6S4EFSS frame` on the reference machine, main e677f954 (before)
  against 3a72a092 (after), two runs a side interleaved (before, after, before, after), each on a quiet host (0.6 to
  0.8 % other CPU). Marks in ms:

  | mark | before 1 | before 2 | after 1 | after 2 | mean before | mean after |
  |---|---|---|---|---|---|---|
  | content-footprint | 14.760 | 14.436 | 13.067 | 13.927 | 14.60 | 13.50 |
  | content-load | 10.327 | 10.139 | 9.729 | 10.539 | 10.23 | 10.13 |

  No regression was seen in these runs: both after means are at or below the before means. The after content-load
  samples spread wider than the before ones (9.729 to 10.539 against 10.139 to 10.327), and two samples a side do
  not establish how small a difference the marks can resolve. The content-footprint gain is most likely run-to-run
  noise rather than an effect of the change.
- Side effect, in the change: a server of other asset packs (the skewed set) now differs in the full digest only, so it
  is a `FullContent` decline. `declines.json`'s texts now say this (structural: other blocks, creatures or terrain;
  full: game values or asset packs; the owner's call, see "For the owner"), and client-test.sh counts `structural 0 content 1`.

## For the owner
The decline texts (`content/local/declines.libsonnet`). A server whose asset packs differ from the client's now differs
in the full digest only: asset packs are tuning. So `structural_content` no longer covers asset packs. What it does
cover is block names, their order and whether they stop light, actor kind names, and worldgen's inputs. Those can
change within the same named content packs, so naming the packs is not enough. The final wording is the owner's.

On main:
- structural_content: "This server's content packs or asset packs differ from yours, so its world could not be read correctly. Use the same game content as the server."
- full_content: "This server's game values differ from yours. Use the same game content as the server."

Proposed (on this branch):
- structural_content: "This server's world is made of other blocks, creatures or terrain than yours, so your game could not read it correctly. Use the same game content as the server."
- full_content: "This server's game values or asset packs differ from yours. Use the same game content as the server."

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-2SMYAVH65PNJUJ37, record fix (DESIGN.md "Proposed amendments"): replace "Until pack contents are
  hashed (slice 5c), the pack names stand in for them in the structural identity." with "Asset packs are tuning:
  `assets.json` is `Identified` and not `Structural`, and all of it, the release, the manifest's digest and each asset
  pack's name and archive's digest, feeds the full digest only." Add the ref `core/src/content/assets.rs#AssetsContent`.
- [x] decision: D-SVTMN53MHEW7BS6X: replace "(identity.rs, world/hash.rs and content/{actors,assets,blocks,worldgen}.rs)"
  with "(identity.rs, world/hash.rs and content/{actors,blocks,worldgen}.rs)", and "`dolls.rs` is not a structural
  source (not `Structural`)." with "`dolls.rs` and `assets.rs` are not structural sources (neither is `Structural`;
  asset packs are tuning, `an_edit_to_the_assets_schema_moves_no_structural_schema_digest`)."
- [x] decision: D-KXNRJ3JUHPPXMNEZ: replace "The asset packs a content set draws from (`assets.json`) are a list hashed
  in its order today, so reordering it would decline a join; they become a sorted set, hashed in sorted order, with
  slice 5c (owner, 2026-12-08, asset-pack-list; B-GE4IO7DBECSNTNTK)." with "The asset packs a content set draws from
  (`assets.json`) are a keyed map, each asset pack's name to its archive's SHA-256, beside the manifest's digest, read
  and hashed in sorted order, so reordering them changes no identity (owner, 2026-12-08, asset-pack-list;
  `asset_packs_written_in_another_order_are_the_same_content`)."
- [x] decision: D-6APLHSJFZUOZ2F3A: add the ref `core/src/actors/stamp.rs#Stamp` (the stamp's format, written by
  `mork-assets unpack`, read by the content load, which holds the folder to `assets.json` through it).
- [x] decision: D-P47MGYQK4IQPVQZO: replace "(the pin's file names through validate_file_name and its tag through
  validate_release, as PinError::Invalid)" with "(the pin's file names through validate_file_name, its tag through
  validate_release and its digests through validate_sha256, as PinError::Invalid)"; add the ref
  `core/src/content/mod.rs#validate_sha256`. The stamp, a loader outside content, judges a folder against content by
  `Stamp::validate_against_assets`, under this record's names.
- [x] decision: milestone shared-world PLAN.md 5c: replace "and their contents are hashed into the identity in place of
  their names." with "and their names, their archives' digests and the manifest's digest are hashed into the full
  digest, the structural identity holding none of them." (The own-install restatement waits on asset-source.)
- [x] perf: asset-packs measured `content-footprint` and `content-load` by deploy frame A/B on the reference machine,
  two interleaved runs a side (main e677f954 against 3a72a092): 14.60 → 13.50 ms and 10.23 → 10.13 ms, no regression seen
  in these runs. Remaining gap: Linux only (the reference machine), Windows' load not measured; and two samples a side
  do not establish the marks' resolution, so a small regression would not show.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 asset packs a sorted set of digests compiled from the pin, tuning only; the stamp's format in the core and
  the content load held to it; the skewed set's decline is now the full digest's, its texts and client test with it
- 2026-12-09 CI green at 6911c636 (runs 48332579529, 48334362015); evidence written
- 2026-12-09 review (pi) addressed at 3a72a092, main merged; CI green (run 48341625292); perf measured by deploy
  frame A/B, no regression
- 2026-12-09 phase execute → finalize
