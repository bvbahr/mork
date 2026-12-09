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
Split the six files, one move commit, then the fix-ups; targeted test; CI.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 execute: from origin/merge/batch31 with origin/main merged in (batch31's tip lacked main's last two commits, which hold B-7IJO56HRZUVOY2Q3)
