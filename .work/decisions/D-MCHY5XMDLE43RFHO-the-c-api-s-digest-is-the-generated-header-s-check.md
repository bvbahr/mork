---
status: accepted
importance: structural
date: 2026-12-09
read_if:
  - you change the C API or the generated header
  - you add a compatibility number that branches would bump by hand
refs:
  - scripts/header.sh
  - capi/build.rs
  - capi/src/state.rs#MORK_API_DIGEST
  - capi/src/ffi.rs#mork_core_check_digest
  - capi/src/ffi.rs#agreed
  - capi/tests/digest_gate.rs
  - client/src/core_digest.c#core_agrees
---

# D-MCHY5XMDLE43RFHO The C API's digest is the generated header's checksum, stamped by the build; nobody assigns it

## Context
MORK_API_VERSION was a hand counter. Parallel branches bumped it to the same number: 10 of its 15 collisions merged cleanly in git, and 2 were committed with a stale number. The lead assigned numbers at merge, which cost a step on every merge that touched the API. The stack retrospective named it (task/api-version-bumps, U-5S3TCUXKA77RGVJD; owner, 2026-12-09: now, stamped, and the word "digest", as mork owes no one backwards compatibility).

## Decision
- The C API's identity is MORK_API_DIGEST, the checksum of the header cbindgen generates. header.sh writes it into the header and build.sh passes it to the library's build, which compiles it in. Nothing is committed and nobody assigns it.
- A library built without the stamp (plain cargo) carries 0, which no C client matches, so it fails closed.
- A client hands its digest to mork_core_check_digest, which takes only that number, before any call that passes a struct the header lays out; a different digest is MorkResult::DigestMismatch. It is the only check, and it binds: the core remembers process-wide that a digest agreed, never forgets it, and until then refuses with DigestMismatch every call that takes or fills a header struct through a pointer and takes no handle (load_settings, load_ui, footprint, init, mork_position_moved, mork_position_to). Every other such call needs the handle only init gives, and reads or writes a header struct or enum through a pointer only once that handle is checked, so a content call's decline is not written for a refused handle (D-4SQBHPR4NLSROU5T). What crosses by value, a handle or a content identity, crosses before any check, and is used only after it. The folder calls cross only bytes and are not gated.
- Two hand counters are left, each pinned on one line beside a fold of its output: WORLDGEN_VERSION, the only name that still says "version", and the ALPN's handshakeN (D-4AKEMTYWHOHIXSMO). The wire's identity is derived too, PROTOCOL_DIGEST (D-4Y4EBIKXBMFBDA77), and so is the structural identity's schema, STRUCTURAL_SCHEMA_DIGEST.

## Why
A value derived from the artefact it guards cannot go stale or be forgotten, and it needs no step at merge: two branches can no longer pick the same next number. Every byte of the generated header, comments included, goes into the checksum. Different checksums establish a mismatch; equal ones do not prove the headers identical, a residual risk a 32-bit CRC accepts. The header is what a C client compiles against, so its checksum is exactly the contract. The check takes a number because a struct crosses soundly only once the digests agree, and a check that reads one would read it before knowing (task/digest-first, U-LFPRWWSALH4KQ3K6). The C compiler makes a client read a result, not make a call, so a client we did not write (D-3HPAQES75JLJC2T7) could skip the check; the gate makes skipping it fail closed at the first call that would cross a struct, where a second digest in MorkConfig reached only footprint and init and left the rest open (owner, 2026-12-11, drive-calls/2026-12-11-open-calls: gate-now; task/digest-gate, U-UVD73EANMUOS64WU). An agreement is never cleared because neither the library nor the client's header can change while the process runs. Equality is all the core needs; release-time compatibility for replacement clients is a separate question, for the first release (B-CIGVZOGUCJ4RVU6V, not pursued before one).

## Consequences
- Every header byte, including comments, contributes to the digest. That is conservative and costs nothing, since client and library are built together.
- The hand counters keep the collision risk; each one's is caught by its golden pin: WORLDGEN_VERSION's, and the ALPN's (D-4AKEMTYWHOHIXSMO).
- A new C API call that takes or fills a header struct without a handle joins the gate (the checklist atop ffi.rs).
- A test of the refusal needs a process where nothing agreed, so it is a test binary of its own; every other C API test agrees first, as a client does.
