---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - agent (drive coder)
created: 2026-12-09
success_criteria:
  - 'No hand counter guards the structural identity: STRUCTURAL_SCHEMA is gone from the code, and what replaces it is derived by the compiler from a named set of sources, nobody assigning it'
  - An edit to a structural declaration moves that derived digest, and a CR LF checkout of the same sources does not (a test in core/src/identity.rs)
  - 'Every structural feed (any code that names feed_structural) lives in a file the sources list: a test fails when one does not'
  - PROTOCOL_DIGEST and the structural schema digest are folded by one function, and the content identity is composed in one place (identity.rs)
  - Tuning still keeps the structural identity and a structural change still moves it (tools/content tests/identity.rs), and ci.yml is green on the branch
---

# task/schema-identity

## Purpose
Make the structural identity's schema a value no branch can collide on: derive it from the source that defines it, as the wire's identity already is, instead of a hand counter git merges silently.

## Scope
In: STRUCTURAL_SCHEMA in core/src/identity.rs and its one reader, MorkAnnouncement::of_this_build; the source digest PROTOCOL_DIGEST uses.
Out: the ALPN's hand counter (B-WVOK6WUD2TFPMURT); the decline text for a schema-only structural disagreement (B-TGJ3WLXDKC3CF33B); WORLDGEN_VERSION.

## Context & constraints
- STRUCTURAL_SCHEMA (a u32, 5) was fed first into the structural identity, so that a build that hashes differently never claims the identity of one that hashed the old way. Its only reader is the fold in `MorkAnnouncement::of_this_build`. The structural identity is read only by the handshake today (`Decline::StructuralContent`); no save or content cache exists yet, though D-2SMYAVH65PNJUJ37 and D-D6P6OYIFXHKOTV7Z key both by it when they come.
- It was bumped 5 times (827a15d8, ec56a2e3, f9178b10, d16b5aba, 3281fb7d), with nothing to make two equal bumps conflict (L-QX5IJODVWULNBLJC).
- Constraints: D-2SMYAVH65PNJUJ37 (each field declared structural or tunable where its content type is defined), D-276Z5EFVMZJ73CIW (no digest depends on std or the platform), D-4Y4EBIKXBMFBDA77 (the precedent).

### Origin
Promoted from backlog: B-BURLS3MFXYSLUGCW STRUCTURAL_SCHEMA is a hand counter with no pin to catch a merged collision

### Why
STRUCTURAL_SCHEMA is still a hand counter with no pin beside it, so two branches that both bump it to the same number merge cleanly (L-QX5IJODVWULNBLJC). WORLDGEN_VERSION is safe only because its golden pin turns such bumps into a conflict.

### Notes
- From task/protocol-digest. Weigh a golden pin of the structural identity's input, as WORLDGEN_VERSION has, or deriving it as PROTOCOL_DIGEST is (D-4Y4EBIKXBMFBDA77).
- Design, the choice: derive (a), not pin (b).
  - What the counter guards is the code that makes the structural identity: which fields each content type feeds as structural (its `impl Identified`, beside the type per D-2SMY), the order they are composed in, and the hasher. That is a set of files: identity.rs (hasher, trait, and now the composition, moved there from announcement.rs so that its module doc's "the one place that defines how either is made" is true), world/hash.rs (FNV-1a), and content/{actors,assets,blocks,worldgen}.rs. Its input can be named as sources, so the records' direction (L-QX5I, D-MCHY, D-4Y4E) applies.
  - A pin (b) would keep a counter and a pinned identity of a fixture beside it: two things a change must touch, and re-pinning alone passes the test without the bump, so the pin enforces the hash, not the counter. The derived digest needs no step and cannot collide by merge order; mork's other identities (MORK_API_DIGEST, PROTOCOL_DIGEST) are already derived, so (a) keeps one way, with one fold (`world::hash::source_digest`, moved from protocol.rs).
  - Narrower inputs were weighed and dropped: digesting only the `impl Identified` blocks would need a bespoke extractor beside the whole-file rule PROTOCOL_DIGEST follows; moving the impls into one file would break D-2SMY's "declared where its schema is defined".
  - No golden pin is added beside it, unlike the wire: the destructuring without `..` in every impl forces a field change into a listed file, and a change of meaning made elsewhere (what a value read from content means) changes the values fed, not the hashing. What the sources could miss is a structural feed in an unlisted file; a test scans core/src for `feed_structural`.
  - Cost: every edit to the four content files (validation, comments, tests) moves the structural identity, as every edit to the protocol's files moves its digest. 25 commits touched them against 5 bumps of the counter. Today that only changes which reason a cross-build handshake is declined for; once saves exist it refuses worlds a code edit could have kept. Refusing is the safe side (D-D6P6). The review showed it needs no owner's call: moving validators, helpers and tests out of the six files keeps every record and leaves the digest to schema changes (Harvest backlog, required before the save slice).
- The ALPN (B-WVOK6WUD2TFPMURT): `source_digest` can fold any file set, but the ALPN names only the layout of Hello, Declined and the start of Announce, which live in protocol.rs with every other message; a digest of that file would move the ALPN with every protocol change, which is what the ALPN must not do. It serves that item only if those layouts move to a file of their own.

## Next
The lead's review and merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1: 62833b62 removes STRUCTURAL_SCHEMA; `rg 'STRUCTURAL_SCHEMA\b' core server client capi tools scripts content` finds nothing. Its replacement, `STRUCTURAL_SCHEMA_DIGEST = source_digest(&STRUCTURAL_SOURCES)` (core/src/identity.rs), is a compile-time constant over six listed files.
- Criterion 2: `identity::tests::a_changed_structural_declaration_changes_the_schema_digest`. Removing blocks' structural `opaque` feed moves the digest, and the same sources with CR LF keep it. It passed locally (`cargo test -p mork-core --lib`, 13 targeted tests ok) and in CI.
- Criterion 3: `identity::tests::every_structural_feed_is_in_the_structural_sources` scans core/src for `feed_structural`, so it also catches a helper written outside an `impl Identified` (as habitus.rs's `feed_tunable` is for tunables). It requires each file's bytes to be one of STRUCTURAL_SOURCES, and at least five of the six to be found. It passed locally and in CI (see Log).
- Criterion 4: `world::hash::source_digest` is the only fold. protocol.rs and identity.rs both import it. `MorkContentIdentity::of` composes both identities, and `MorkAnnouncement::of_this_build` calls it.
- Criterion 5: `cargo test -p mork-content --test identity` passed locally (2 ok). CI run 48245320260 on 62833b62 is green: windows in 2m28s, and linux green through Check, Test, Pinned assets and Scenarios.
- After the review and the merge of origin/main: CI run 48247595264 on a4d3248f is green (linux 13m48s, windows 2m33s); it covers criteria 2, 3 and 5 at the branch tip.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: The structural identity's schema is a digest of its source, not a hand counter (refs: core/src/identity.rs#STRUCTURAL_SCHEMA_DIGEST, core/src/identity.rs#STRUCTURAL_SOURCES, core/src/world/hash.rs#source_digest). STRUCTURAL_SCHEMA_DIGEST is the FNV-1a source digest of identity.rs, world/hash.rs and content/{actors,assets,blocks,worldgen}.rs, folded by the compiler with world::hash::source_digest, the same fold PROTOCOL_DIGEST uses. It is fed first into the structural identity. Every byte but carriage returns counts, comments and tests included. A test requires every file that names `feed_structural` to be a listed source. No golden pin backs it, unlike the wire. Every `impl Identified` destructures its type without `..`, so a field change is forced into a listed file. A change of meaning made elsewhere changes the values fed, not the hashing. The only gap the sources could leave is a structural feed in an unlisted file, which the test covers. Why: a derived value cannot collide by merge order (L-QX5IJODVWULNBLJC), it needs no step at merge, and it keeps one way across mork's identities (D-MCHY5XMDLE43RFHO, D-4Y4EBIKXBMFBDA77). A pin of a fixture's identity would keep a counter that re-pinning alone passes. Consequence: any edit to those six files moves the structural identity and, once saves exist, refuses worlds that edit could have kept. That is the safe side of D-D6P6OYIFXHKOTV7Z.
- [x] learning: amend L-QX5IJODVWULNBLJC's Why: "STRUCTURAL_SCHEMA has given way to STRUCTURAL_SCHEMA_DIGEST (task/schema-identity); WORLDGEN_VERSION is the last hand counter of an identity, kept safe by its golden pin."
- [x] decision: amend D-MCHY5XMDLE43RFHO's Consequences and Decision: "Version" names only WORLDGEN_VERSION. STRUCTURAL_SCHEMA is derived now (STRUCTURAL_SCHEMA_DIGEST), so drop "STRUCTURAL_SCHEMA's is not (backlog)".
- [x] decision: amend D-2SMYAVH65PNJUJ37's refs: add core/src/identity.rs#MorkContentIdentity (the identities are composed there now, no longer in announcement.rs#of_this_build).
- [x] decision: D-4Y4EBIKXBMFBDA77 gains ref core/src/world/hash.rs#source_digest (the fold moved there)
- [x] backlog: note on B-TGJ3WLXDKC3CF33B, and correct its line 16: the schema is no longer STRUCTURAL_SCHEMA in announcement.rs's of_this_build. It is STRUCTURAL_SCHEMA_DIGEST, fed in identity.rs's MorkContentIdentity::of. Since task/schema-identity, two builds whose structural source files differ in any byte (a comment, a validator) are declined StructuralContent with identical packs. A schema-only disagreement is now common between builds, not rare, so the decline text that blames the packs misleads more often.
- [x] backlog: nothing covers the order of the full digest's feeds in content/habitus.rs (`HabitusContent::feed_tunable`, outside every source digest). Swapping two feeds lets two builds with swapped values agree on `full`. This predates task/schema-identity; the old STRUCTURAL_SCHEMA counter did not cover it either.
- [x] backlog (priority 2, required before the save slice): the six structural source files hold only schema, declaration and hashing: validators, helpers and tests move to sibling files (validate delegating out, mod tests in its own file), so the structural digest moves on a schema change and seldom otherwise; D-2SMYAVH65PNJUJ37's rule (fields declared where the type is) holds. Required before saves are keyed by the structural identity: today about 25 commits touched the content files against 5 real schema changes, and D-2SMY, D-D6P6OYIFXHKOTV7Z and D-276Z5EFVMZJ73CIW all say an edit that changes nothing stored must not cost a world.
- [x] perf: No run-time surface. STRUCTURAL_SCHEMA_DIGEST is a compile-time constant, and the identity is still hashed once per content load, with 4 more bytes (a u64 where a u32 was). The compile cost is the const fold over 41 KB of source, which is negligible. Nothing is left undone and no gaps remain.

## Log
- 2026-12-09 initialized
- 2026-12-09 execute: derive the structural schema from its source (design in Notes)
- 2026-12-09 Fable review addressed: the coverage test's needle is feed_structural, the doc says carriage returns are dropped, the harvest is corrected, and the owner question is a backlog line; merged origin/main
- 2026-12-09 harvested: decision D-SVTMN53MHEW7BS6X; L-QX5I, D-MCHY, D-2SMY, D-4Y4E amended; B-TGJ3 noted and corrected; backlog B-TOGTQ46R3PBUGNPZ, B-7IJO56HRZUVOY2Q3 (p2). perf: no run-time surface; a compile-time constant over 41 KB of source
- 2026-12-09 phase execute → finalize
