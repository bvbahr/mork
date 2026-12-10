---
status: accepted
date: 2026-12-09
read_if:
  - you change Hello, Declined or the start of Announce, or the ALPN
  - you keep a number that branches bump by hand
refs:
  - core/src/protocol.rs#ALPN
  - core/src/protocol.rs#the_layout_a_peer_of_another_protocol_must_read_is_pinned_by_the_alpn
  - core/src/world/worldgen.rs#worldgen_is_pinned_across_builds
---

# D-4AKEMTYWHOHIXSMO The ALPN stays a hand counter, pinned on one line beside a fold of the layout it names, as WORLDGEN_VERSION is

## Context
The ALPN (mork/handshake3 since Declined carries its detail, task/decline-detail) names the layout of Hello, Declined and the start of Announce. Its test pinned the ALPN on a line apart from the layout's, so two branches that bumped it to the same name for different layouts merged cleanly (a git experiment, task/alpn-identity).

## Decision
- The ALPN stays a counter.
- Its test folds a Hello, a Declined of ProtocolDigest and the start of an Announce (a fixed digest whose bytes all differ), each after its length, into one value and asserts (ALPN, value) on one line. A missed move fails, and two branches' bumps for different layouts meet in a git conflict on that line, whose merged layout takes a name past both.

## Why
The ALPN must stay put while the rest of the protocol changes, so that skew is declined with a reason (D-HH3NYQT5LVTDT3SP). A digest of a source file of the handshake's layouts would move on comments and refactors, turning declines into connect failures, and would split the one Message codec for three messages. A fold of the encoded bytes at run time would put sample messages into production code to name a layout that has moved once.

## Consequences
- Resolving the conflict still needs a person to pick the next name, as WORLDGEN_VERSION's does.
- Re-pinning the value without moving the name passes the test, the weakness D-SVTMN53MHEW7BS6X names; it is accepted here because a derived name would defeat the ALPN's purpose, and reviews hold it.
- mork's rule for its identities is one: derive where a spurious move fails safe (MORK_API_DIGEST, PROTOCOL_DIGEST, STRUCTURAL_SCHEMA_DIGEST); keep a counter pinned on one line beside a fold of its output where a spurious move destroys the number's purpose (the ALPN, and WORLDGEN_VERSION, which names output, not source).
- No run-time cost: test only.
