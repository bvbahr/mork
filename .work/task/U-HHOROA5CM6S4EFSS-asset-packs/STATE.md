---
phase: execute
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
CI on the branch; then the report to the lead.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: D-2SMYAVH65PNJUJ37, record fix (DESIGN.md "Proposed amendments"): replace "Until pack contents are
  hashed (slice 5c), the pack names stand in for them in the structural identity." with "Asset packs are tuning:
  `assets.json` is `Identified` and not `Structural`, and its digests, the manifest's and each asset pack's archive's,
  feed the full digest only." Add the ref `core/src/content/assets.rs#AssetsContent`.
- [ ] decision: D-SVTMN53MHEW7BS6X: replace "(identity.rs, world/hash.rs and content/{actors,assets,blocks,worldgen}.rs)"
  with "(identity.rs, world/hash.rs and content/{actors,blocks,worldgen}.rs)", and "`dolls.rs` is not a structural
  source (not `Structural`)." with "`dolls.rs` and `assets.rs` are not structural sources (neither is `Structural`;
  asset packs are tuning, `an_edit_to_the_assets_schema_moves_no_structural_schema_digest`)."
- [ ] decision: D-KXNRJ3JUHPPXMNEZ: replace "The asset packs a content set draws from (`assets.json`) are a list hashed
  in its order today, so reordering it would decline a join; they become a sorted set, hashed in sorted order, with
  slice 5c (owner, 2026-12-08, asset-pack-list; B-GE4IO7DBECSNTNTK)." with "The asset packs a content set draws from
  (`assets.json`) are a keyed map, each asset pack's name to its archive's SHA-256, beside the manifest's digest, read
  and hashed in sorted order, so reordering them changes no identity (owner, 2026-12-08, asset-pack-list;
  `asset_packs_written_in_another_order_are_the_same_content`)."
- [ ] decision: D-6APLHSJFZUOZ2F3A: add the ref `core/src/actors/stamp.rs#Stamp` (the stamp's format, written by
  `mork-assets unpack`, read by the content load, which holds the folder to `assets.json` through it).
- [ ] decision: D-P47MGYQK4IQPVQZO: replace "(the pin's file names through validate_file_name and its tag through
  validate_release, as PinError::Invalid)" with "(the pin's file names through validate_file_name, its tag through
  validate_release and its digests through validate_sha256, as PinError::Invalid)"; add the ref
  `core/src/content/mod.rs#validate_sha256`. The stamp, a loader outside content, judges a folder against content by
  `Stamp::validate_against_assets`, under this record's names.
- [ ] decision: milestone shared-world PLAN.md 5c: replace "and their contents are hashed into the identity in place of
  their names." with "and their contents, by the archives' digests, are hashed into the full digest in place of their
  names." (The own-install restatement waits on asset-source.)

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 asset packs a sorted set of digests compiled from the pin, tuning only; the stamp's format in the core and
  the content load held to it; the skewed set's decline is now the full digest's, its texts and client test with it
