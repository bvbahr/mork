---
phase: execute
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
implement DESIGN.md: PROTOCOL_DIGEST, the golden pin, the handshake and names, then CI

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
- 2026-12-09 phase initialize → execute
