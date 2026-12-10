---
status: accepted
date: 2026-12-09
read_if:
  - you change the wire's messages or payloads
  - you change streams or the session's order in core/src/net or server/src/session.rs
  - you change what a decoder accepts of a message (is_well_formed, pitch_is_valid, VoxelWidth::for_kinds, Look::new), or judge it anywhere else outside the protocol sources
refs:
  - core/src/protocol.rs#PROTOCOL_DIGEST
  - core/src/protocol.rs#PROTOCOL_SOURCES
  - core/src/world/hash.rs#source_digest
  - core/src/announcement.rs#protocol_disagreement
  - core/src/announcement.rs#is_well_formed
  - core/src/content/shared.rs#SharedContent
---

# D-4Y4EBIKXBMFBDA77 The wire's identity is a digest of the source that lays it out, backed by a golden pin

## Context
The wire's identity was PROTOCOL_VERSION, a hand counter bumped by whoever changed a message. Parallel branches bumped it to the same value three times and git merged the line silently (L-QX5IJODVWULNBLJC), as MORK_API_VERSION had until D-MCHY5XMDLE43RFHO derived it. The wire has no generated artefact to checksum as the C API has its header.

## Decision
The wire's identity is PROTOCOL_DIGEST, a u64 FNV-1a the compiler folds from the source that lays the messages out: the files listed once in PROTOCOL_SOURCES: the layout's (core/src/protocol.rs, world/codec.rs, world/hash.rs, world/sky.rs), the one load of the shared content (content/shared.rs) and its identity (identity.rs), and every shared file's schema (content/{actors,assets,blocks,dolls,worldgen}.rs); a source test (`the_protocol_sources_are_the_layout_the_one_load_and_every_shared_files_schema`) holds the list to exactly these, the schemas found as every file with an `impl Identified` or `impl Structural`, every byte but carriage returns, comments and tests included. A golden pin in protocol.rs of every message's encoding, a chunk's payload both ways and a column's heights, catches a layout change made elsewhere (a constant, a block type): it fails until re-pinned in protocol.rs, which moves the digest. Nobody assigns it. The client's hello and the announcement carry it, and a join between builds whose digests differ is declined (D-HH3NYQT5LVTDT3SP).

## Why
A derived identity cannot collide by merge order. The source text is the precedent D-MCHY5XMDLE43RFHO set for the C API (every byte, comments included), and unlike a stamped value it is right in a plain cargo build, where a stamp would be empty and fail open. Comparing build ids would decline over changes that cannot affect play, reversing D-SD7M4DRPYS7VCG7N. Different digests establish a mismatch; equal ones do not prove the sources identical, the residual risk D-MCHY5XMDLE43RFHO accepts at 32 bits, here at 64.

## Consequences
- Builds whose source files differ only in a comment or a test decline each other: D-SD7M4DRPYS7VCG7N's "changes that cannot affect play" no longer covers edits to those files.
- A change to the session made only in core/src/net or server/src/session.rs (a stream, the order of messages) moves neither the digest nor the pin unless protocol.rs's module doc, which describes the session, changes with it; reviews hold that.
- The pin holds the bytes a message is written as, not the bytes a decoder accepts. Part of that is judged outside the protocol sources (is_well_formed, pitch_is_valid, VoxelWidth::for_kinds, Look::new), so a change there moves the digest through the refusal tests in protocol.rs that name each of their bounds by value (an_announce_with_an_announcement_no_build_makes_is_refused, an_announcement_decodes_within_bounds_named_by_value, a_pitch_past_straight_up_or_down_is_refused, an_input_that_names_what_its_build_does_not_is_refused). A rule added to one of them, or a judge added outside the protocol sources, needs its own case there; reviews hold that.
- A change to a shared content type's file, even one that tunes nothing, moves the digest, so two builds that would read the shared payload otherwise decline each other at the hello (D-HH3NYQT5LVTDT3SP).
- The ALPN (mork/handshake3) stays a hand counter, pinned on one line beside a fold of the layout it names, and bounded by the digest (D-4AKEMTYWHOHIXSMO).
- No run-time cost: the digest is a compile-time constant; Hello and Announce each carry 4 more bytes.
