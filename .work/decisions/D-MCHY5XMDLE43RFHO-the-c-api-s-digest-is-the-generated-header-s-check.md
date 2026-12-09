---
status: accepted
date: 2026-12-09
read_if:
  - you change the C API or the generated header
  - you add a compatibility number that branches would bump by hand
refs:
  - scripts/header.sh
  - capi/build.rs
  - capi/src/state.rs#MORK_API_DIGEST
---

# D-MCHY5XMDLE43RFHO The C API's digest is the generated header's checksum, stamped by the build; nobody assigns it

## Context
MORK_API_VERSION was a hand counter. Parallel branches bumped it to the same number: 10 of its 15 collisions merged cleanly in git, and 2 were committed with a stale number. The lead assigned numbers at merge, which cost a step on every merge that touched the API. The stack retrospective named it (task/api-version-bumps, U-5S3TCUXKA77RGVJD; owner, 2026-12-09: now, stamped, and the word "digest", as mork owes no one backwards compatibility).

## Decision
- The C API's identity is MORK_API_DIGEST, the checksum of the header cbindgen generates. header.sh writes it into the header and build.sh passes it to the library's build, which compiles it in. Nothing is committed and nobody assigns it.
- A library built without the stamp (plain cargo) carries 0, which no C client matches, so it fails closed.
- MorkConfig::api_digest carries it at init; a different digest is MorkResult::DigestMismatch.
- "Version" names only the hand counters left: PROTOCOL_VERSION, WORLDGEN_VERSION and STRUCTURAL_SCHEMA.

## Why
A value derived from the artefact it guards cannot go stale or be forgotten, and it needs no step at merge: two branches can no longer pick the same next number. Every byte of the generated header, comments included, goes into the checksum. Different checksums establish a mismatch; equal ones do not prove the headers identical, a residual risk a 32-bit CRC accepts. The header is what a C client compiles against, so its checksum is exactly the contract. Equality is all init needs; release-time compatibility for replacement clients is a separate question (B-CIGVZOGUCJ4RVU6V).

## Consequences
- Every header byte, including comments, contributes to the digest. That is conservative and costs nothing, since client and library are built together.
- The hand counters keep the collision risk; PROTOCOL_VERSION's is the larger (backlog).
