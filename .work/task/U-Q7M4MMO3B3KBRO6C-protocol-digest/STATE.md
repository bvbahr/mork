---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - two builds whose wire messages differ refuse each other at the handshake, without anyone bumping a number by hand
  - a test shows a changed message definition changes what the handshake compares
  - the hand-bumped PROTOCOL_VERSION is gone or plainly derived, and every doc and record naming it is true
  - CI green
---

# task/protocol-digest

## Purpose
Replace the hand-bumped `PROTOCOL_VERSION` with a value derived from the wire's own definition, so
that two builds whose messages differ refuse each other at the handshake without anyone assigning a
number.

## Scope
In: `PROTOCOL_DIGEST` derived at compile time, the golden pin of every message's encoding, the
handshake and the decline carrying the digest, the ALPN that follows the wider `Hello`, every name,
doc and test that said "protocol version".
Out: comparing build ids (a product call, D-SD7M4DRPYS7VCG7N); release-time compatibility
(B-CIGVZOGUCJ4RVU6V); the session's meaning outside `protocol.rs` (DESIGN, Risks).

## Context & constraints
D-MCHY5XMDLE43RFHO made the C API's identity the generated header's checksum; the wire has no
generated artefact, so the digest is taken over the source that lays it out (DESIGN.md). The cornerstone
D-B55FU43Y54ZJ5EEM is untouched: one protocol path for single player and multiplayer stays.

### Origin
Promoted from backlog: B-JKYVRQPIMDVHRS44 PROTOCOL_VERSION collides between branches as the API counter did, with more at stake

### Why
PROTOCOL_VERSION is bumped by hand. Its 3 collisions between branches all merged cleanly in git, one committed stale (751c35b) (L-QX5IJODVWULNBLJC). Unlike the API digest, its check fires for real between separately built server and client, and the build id is not compared (core/src/announcement.rs), so two builds whose branches collided would talk and misread each other's messages.

### Notes
- From task/api-version-bumps (U-5S3TCUXKA77RGVJD). The wire has no generated artefact to checksum as the header is, so it needs its own remedy (a digest over the message definitions, or the build id in the announcement).


## Next
the lead's review and merge; the Harvest lines are the lead's

## Evidence
- **Two builds whose wire differs refuse each other, with no number to bump.** `PROTOCOL_DIGEST`
  (`core/src/protocol.rs`) is folded by the compiler from the text of `protocol.rs`,
  `world/codec.rs`, `world/hash.rs` and `world/sky.rs`; no line holds a number. The hello and the
  announcement carry it (`Message::Hello { protocol_digest }`, `MorkAnnouncement::protocol_digest`)
  and `protocol_disagreement` declines on any difference, as the scenario tests show
  (`server/tests/scenarios/handshake.rs`: `a_client_of_another_protocol_is_declined_by_the_server_at_its_hello`,
  `a_server_of_another_protocol_declines_a_client_that_speaks_ours`). A layout change from outside
  those files fails `every_message_is_pinned_so_that_a_change_to_the_wire_moves_its_digest`, whose
  re-pin in `protocol.rs` moves the digest. Since the review it also pins the payloads as their
  encoders write them (`codec::encode` of a chunk of runs and of a raw chunk, `encode_heights`), so a
  change to `VOLUME` or `Blocks` fails it too. The four files are listed once, `PROTOCOL_SOURCES`.
- **A test shows a changed definition changes what the handshake compares.**
  `a_changed_message_definition_changes_the_protocol_digest`: `PROTOCOL_SOURCES` with the hello's
  decoder reading a `u32` give another digest than `PROTOCOL_DIGEST`, which is `source_digest` of
  them; CR LF line ends give the same. Passed locally (`cargo test -p mork-core --lib protocol::`, 22 of 22 with
  the pin set).
- **`PROTOCOL_VERSION` is gone and every name says digest.** No `PROTOCOL_VERSION`,
  `protocol_version`, `ProtocolVersion` or `protocol-version` is left outside `.work/`
  (`Decline::ProtocolDigest`, `MorkDecline_ProtocolDigest`, content key `protocol_digest`, UI name
  `protocol-digest`). Records that name it are the lead's: Harvest. Closed units' docs (shared-world
  milestone, avatar slice) keep it as history.
- **CI green:** run 48229192916 on 9a4d094 (linux check and test, windows), both jobs green. The
  first run (48228526254, on 7591a8e) failed on three clippy findings, fixed in 9a4d094. After the
  Fable review's fixes: run 48230813023 on fb0ef76, linux and windows green.

## Harvest
- [x] decision: The wire's identity is PROTOCOL_DIGEST, a u64 FNV-1a the compiler folds from the source that lays the messages out (core/src/protocol.rs, world/codec.rs, world/hash.rs, world/sky.rs; comments, tests, everything but carriage returns), backed by a golden pin of every message's encoding in protocol.rs, so a layout change made elsewhere is re-pinned there and moves it; nobody assigns it. Why: a counter is a guess about merge order (L-QX5IJODVWULNBLJC), and the wire has no generated artefact to checksum as the C API has (D-MCHY5XMDLE43RFHO); comparing build ids would reverse D-SD7M4DRPYS7VCG7N; a stamped value would be 0 in every plain-cargo build and fail open. Cost: builds whose four files differ in a comment refuse each other; and a change to the session made only in core/src/net or server/src/session.rs (a stream, the order of messages) moves neither the digest nor the pin unless protocol.rs's module doc, which describes the session, is changed with it: reviews hold that. read_if: you change the wire's messages or payloads; you change streams or the session's order in core/src/net or server/src/session.rs. refs: core/src/protocol.rs#PROTOCOL_DIGEST, core/src/protocol.rs#source_digest, core/src/announcement.rs#protocol_disagreement. (task/protocol-digest, U-Q7M4MMO3B3KBRO6C; DESIGN.md)
- [x] decision: D-MCHY5XMDLE43RFHO: "Version names only the hand counters left" loses PROTOCOL_VERSION (WORLDGEN_VERSION and STRUCTURAL_SCHEMA stay); the consequence "PROTOCOL_VERSION's is the larger (backlog)" is done by the decision above.
- [x] decision: D-SD7M4DRPYS7VCG7N: cross-reference the decision above. A comment-only or test-only edit to PROTOCOL_SOURCES now declines a join, which narrows that record's "changes that cannot affect play" from "every change but protocol, worldgen and content" to exclude edits to those four files.
- [x] decision: D-HH3NYQT5LVTDT3SP: "The client's hello carries the core's protocol version" becomes "protocol digest"; its ALPN is now mork/handshake2.
- [x] learning: L-QX5IJODVWULNBLJC: add that PROTOCOL_VERSION was replaced by a derived digest as MORK_API_VERSION was; WORLDGEN_VERSION's own golden pin (worldgen_is_pinned_across_builds) turns two branches' bumps into a git conflict on the pin line, which is why it can stay a counter.
- [x] backlog: STRUCTURAL_SCHEMA is still a hand counter with no pin beside it; two branches that both bump it merge cleanly. Weigh a pin of the structural identity's input, as WORLDGEN_VERSION has, or a derivation.
- [x] backlog: the ALPN (mork/handshake2) is still a hand counter, moved whenever the layout of Hello, Declined or the start of Announce changes. Its golden test (the_layout_a_peer_of_another_protocol_must_read_is_pinned_by_the_alpn) fails on a missed move, and a collision is bounded by the digest, which still declines the peer; the harm is a connect failure in place of a decline. Weigh deriving it, or leave it with that bound.
- [x] perf: no run-time cost: the digest is a compile-time constant (about 90 KB of text folded, far under rustc's const-eval lint); a join's Hello and Announce each carry 4 more bytes. No gaps.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 CI 48228526254 failed on clippy (similar_names, match_same_arms, inconsistent_struct_constructor); fixed
- 2026-12-09 Fable review (merge after fixes): payloads pinned as encoded, PROTOCOL_SOURCES once, Harvest gaps named, reflow, rename
- 2026-12-09 phase execute → finalize
