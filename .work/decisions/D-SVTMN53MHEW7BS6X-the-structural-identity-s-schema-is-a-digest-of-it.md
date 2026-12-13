---
status: accepted
importance: structural
date: 2026-12-09
read_if:
  - you change a structural content type or what feeds the structural identity
  - you add a file that declares structural content
refs:
  - core/src/identity.rs#STRUCTURAL_SCHEMA_DIGEST
  - core/src/identity.rs#STRUCTURAL_SOURCES
  - core/src/world/hash.rs#source_digest
  - core/src/content/mod.rs#Structural
  - test-support/src/sources.rs#agree
---

# D-SVTMN53MHEW7BS6X The structural identity's schema is a digest of its source, not a hand counter

## Context
The structural identity's schema was STRUCTURAL_SCHEMA, a hand counter with no pin beside it, so two branches that bumped it to the same number merged cleanly (L-QX5IJODVWULNBLJC), as MORK_API_VERSION and PROTOCOL_VERSION had until they were derived.

## Decision
- STRUCTURAL_SCHEMA_DIGEST is the FNV-1a source digest of the files listed once in STRUCTURAL_SOURCES (`core/src/identity.rs`: `identity.rs`, `world/hash.rs` and every file with an `impl Structural`), folded by the compiler with world::hash::source_digest, the fold PROTOCOL_DIGEST uses. It is fed first into the structural identity.
- Every byte but carriage returns counts, comments included.
- Its source test (`the_structural_sources_are_this_file_the_hash_and_every_structural_feed`) reads the core's files as Rust (`mork_test_support::sources::agree`) and requires `STRUCTURAL_SOURCES` to be exactly `identity.rs`, `world/hash.rs` and every file with an `impl Structural` in compiled code. `identity.rs` feeds `SharedContent` whole; tunable-only shared schemas (`core/src/identity.rs#MorkContentIdentity::of`) are not structural sources (none is `Structural`; asset packs are tuning, `an_edit_to_the_assets_schema_moves_no_structural_schema_digest`). No golden pin backs it, unlike the wire: every `impl Identified` destructures its type without `..`, so a field change is forced into a listed file, and a change of meaning made elsewhere changes the values fed, not the hashing.

## Why
A derived value cannot collide by merge order (L-QX5IJODVWULNBLJC), needs no step at merge, and keeps one way across mork's identities (D-MCHY5XMDLE43RFHO, D-4Y4EBIKXBMFBDA77). A pin of a fixture's identity would keep a counter that re-pinning alone passes.

## Consequences
- Any edit to the listed files moves the structural identity and, once saves exist, refuses worlds that edit could have kept: the safe side of D-D6P6OYIFXHKOTV7Z. The files therefore hold only schema (the types content declares and the numbering that says what a stored number means), declaration and hashing; validation, helpers, loaders and tests are in their child modules (`<file>/validate.rs`, `<file>/tests.rs`, and one named for what it gives the code), which are not sources (task/structural-split). A change in a listed file asks whether it changes what content declares, how it is hashed, or what a stored number means; if not, it belongs in a child.
- Derivations of content (the palette, role resolution) and the wire's chunk hash are not in the sources: a change of their meaning changes the values fed or generated, which the worldgen and wire pins guard, not the hashing.
- The only gap the sources could leave is a structural feed in an unlisted file, which the test covers.
- No run-time cost: a compile-time constant; the identity carries a u64 where a u32 was.
