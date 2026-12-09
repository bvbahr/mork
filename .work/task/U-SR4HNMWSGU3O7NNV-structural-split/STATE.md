---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - agent (drive coder)
created: 2026-12-09
success_criteria:
  - 'The six STRUCTURAL_SOURCES files (identity.rs, world/hash.rs, content/{actors,assets,blocks,worldgen}.rs) hold only schema (the types content declares and the numbering that says what a stored number means), declaration and hashing; every validator, helper, loader and test of them lives in a child module file (`<file>/validate.rs`, `<file>/tests.rs`, and one named for what it gives the code)'
  - 'Each item kept or moved is judged by one question, written per file in Evidence: does a change to it change what is stored or how a world is generated'
  - 'Pure moves: no behaviour, name or public path changes (`content::HabitusTable`, `identity::BUILD_ID` and the rest resolve as before); the only non-move edits are imports, a visibility widened to reach a moved test, the identity docs that describe the sources, and the feed test skipping its own file'
  - 'STRUCTURAL_SOURCES is still the six files, and `every_structural_feed_is_in_the_structural_sources` passes'
  - '`cargo test -p mork-core content identity` passes locally, and ci.yml passes on the branch tip'
---

# task/structural-split

## Purpose
Make STRUCTURAL_SCHEMA_DIGEST move on a schema change and seldom otherwise, before saves are keyed by the structural
identity (D-SVTMN53MHEW7BS6X's Consequences).

## Scope
In: splitting the six structural source files into what stays (schema, declaration, hashing) and child modules for
the rest; the identity docs that describe the sources.
Out: any behaviour change, renames, changing which files are sources, a golden pin of the structural identity.

## Context & constraints
- D-SVTMN53MHEW7BS6X: every byte of the six files counts. D-2SMYAVH65PNJUJ37: a field is declared structural or
  tunable where its type is defined, so the types and their `impl Identified` stay together.
- world/hash.rs is also a PROTOCOL_SOURCES file (D-4Y4EBIKXBMFBDA77).
- D-P47MGYQK4IQPVQZO: one shape of validation (`impl Content::validate`, `validate_against_*`), kept as is: the
  impls move whole.
- Precedent for a child test file: capi/src/remotes.rs declares `mod tests;` in capi/src/remotes/tests.rs.

### Origin
Promoted from backlog: B-7IJO56HRZUVOY2Q3 The structural source files hold only schema, declaration and hashing

### Why
Any byte of the six structural source files moves STRUCTURAL_SCHEMA_DIGEST, and once saves are keyed by the structural identity, every such edit refuses worlds. About 25 commits touched those files against 5 real schema changes; D-2SMYAVH65PNJUJ37, D-D6P6OYIFXHKOTV7Z and D-276Z5EFVMZJ73CIW all say an edit that changes nothing stored must not cost a world.

### Notes
- From task/schema-identity. The six files hold only schema, declaration and hashing: validators, helpers and tests move to sibling files (validate delegating out, mod tests in its own file), so the digest moves on a schema change and seldom otherwise; D-2SMY's rule (fields declared where the type is) holds.
- Required before the save slice.

## Next
Review; then merge origin/main in once batch31 lands.

## Evidence
- Criterion 1 (only schema, declaration, hashing). Lines before -> after: identity.rs 218 -> 133, world/hash.rs 59 -> 43,
  content/actors.rs 287 -> 73, assets.rs 78 -> 33, blocks.rs 180 -> 68, worldgen.rs 159 -> 84 (981 -> 434). The rest
  is in child modules that are not sources: identity/{build_id,tests}.rs, world/hash/tests.rs,
  content/actors/{kinds,validate,tests}.rs, assets/{validate,tests}.rs, blocks/{table,validate,tests}.rs,
  worldgen/{world,validate,tests}.rs.
- Criterion 2 (the judgement, per file):
  - identity.rs keeps STRUCTURAL_SCHEMA_DIGEST, STRUCTURAL_SOURCES, MorkContentIdentity::of (composition),
    IdentityHasher, Identified: the identity machinery. The build id (MORK_BUILD_ID_BYTES, BUILD_ID, padded) names the
    code, not content, and its change keys nothing stored: to identity/build_id.rs, re-exported.
  - world/hash.rs keeps all of its code: fnv1a_step, OFFSET_BASIS, PRIME, source_digest, chunk_hash are each hashing,
    and the file is a PROTOCOL_SOURCES file too (chunk_hash is the wire's, not the structural identity's: kept, as
    moving it would take it out of the protocol digest). Its tests move.
  - actors.rs keeps the three types (fields, serde attributes, the `try_from` that types KindModel), kind_number (the
    rank that says what a stored kind number means, D-KXNRJ3JUHPPXMNEZ) and impl Identified. impl Content, the
    validate_against_* pair, KindModel's text form (TryFrom, which validates, and Display) and validate_file_name go to
    actors/validate.rs; MAX_ACTOR_KINDS, HabitusTable and models/player_kind/player_habitus/habitus_table (what the
    code runs on, no stored meaning) to actors/kinds.rs.
  - assets.rs keeps AssetsContent and impl Identified; impl Content and validate_asset_pack_name to assets/validate.rs.
  - blocks.rs keeps both types, in_id_order and id (the id numbering a chunk stores) and impl Identified; impl Content
    to blocks/validate.rs; the palette (table, From<&BlockContent> for MorkBlock: what the running world holds, light
    and solidity, never stored) to blocks/table.rs.
  - worldgen.rs keeps both types, RolesContent::single (fed and resolved), resolve (which block fills each role: a
    change to it changes what is generated) and impl Identified; impl Content to worldgen/validate.rs; WorldContent and
    its loader to worldgen/world.rs.
  - What still moves the digest: a change to a type that content declares (a field, its type, a serde attribute), to
    what is fed structural or tunable, to the numbering of blocks or kinds, to role resolution, to the hasher or the
    FNV-1a, to chunk_hash, and to the comments of those six files. A validator, bound, helper, loader or test does not.
- Criterion 3 (pure moves): commit de44e512 moves only, with imports following; public paths kept by `pub use`
  (identity::BUILD_ID, content::HabitusTable, content::MAX_ACTOR_KINDS, content::WorldContent), no crate outside core
  touched. Fix-ups in the next commit: validate_asset_pack_name is pub(super) for assets/tests.rs, the identity docs
  say what the sources hold, and the feed test skips its own file (it names `feed_structural`).
- Criterion 4: STRUCTURAL_SOURCES unchanged (six files); every_structural_feed_is_in_the_structural_sources passes.
- Criterion 5: `cargo test -p mork-core --lib -- content identity world::hash` 46 passed, `-- protocol` 23 passed
  (the wire pin holds although hash.rs moved PROTOCOL_DIGEST once), `cargo fmt --check` clean, locally under the
  shared lock. CI 48252394118 green (linux check and test, windows) at 25ae4044.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: amend D-SVTMN53MHEW7BS6X's Consequences, first bullet, to: "Any edit to the listed files moves the structural identity and, once saves exist, refuses worlds that edit could have kept: the safe side of D-D6P6OYIFXHKOTV7Z. The files therefore hold only schema (the types content declares and the numbering that says what a stored number means), declaration and hashing; validation, helpers, loaders and tests are in their child modules (`<file>/validate.rs`, `<file>/tests.rs`, and one named for what it gives the code), which are not sources (task/structural-split). A change in a listed file asks whether it changes what is stored or how a world is generated; if not, it belongs in a child."
- [ ] decision: fix D-P47MGYQK4IQPVQZO's ref `core/src/content/actors.rs#validate_against_tick` to `core/src/content/actors/validate.rs#validate_against_tick` (dev-proc check flags it).
- [ ] decision: fix D-X2RP3UPR2HQ62XAI's ref `core/src/content/actors.rs#HabitusTable` to `core/src/content/actors/kinds.rs#HabitusTable` (dev-proc check flags it).
- [ ] perf: no performance surface: moves of source between modules, no code path changed; the digests stay compile-time constants. No gaps.

## Log
- 2026-12-09 initialized
- 2026-12-09 execute: from origin/merge/batch31 with origin/main merged in (batch31's tip lacked main's last two commits, which hold B-7IJO56HRZUVOY2Q3)
