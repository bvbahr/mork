---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'The unit''s Notes weigh (a) deriving the ALPN from a file of the handshake layouts, (b) keeping the counter as it is and (c) any better answer, against: whether two branches'' identical bumps with different layouts merge cleanly past today''s golden test (shown by a git experiment), what a peer of an older build sees under each, and what L-QX5IJODVWULNBLJC, D-4Y4EBIKXBMFBDA77 and D-HH3NYQT5LVTDT3SP say of the ALPN'
  - The chosen answer is in the code and its docs (the ALPN's doc and pin in core/src/protocol.rs), and a collision of two branches' bumps with different layouts is no longer a clean merge
  - CI (ci.yml) is green on task/alpn-identity at the tip, if code changed
  - Harvest names the decision line and the record changes the answer needs (D-HH3NYQT5LVTDT3SP, D-4Y4EBIKXBMFBDA77, L-QX5IJODVWULNBLJC, D-MCHY5XMDLE43RFHO, the backlog item), with exact text
---

# task/alpn-identity

## Purpose
Decide how the ALPN (mork/handshakeN) is kept honest: derived, a hand counter as it is, or a counter whose pin makes two branches' bumps conflict; record the reasoning and make the code match.

## Scope
In: how the ALPN is kept: its doc and golden test in core/src/protocol.rs, and the record lines the answer needs (Harvest).
Out: the protocol digest and its pin; the handshake's messages themselves; WORLDGEN_VERSION and STRUCTURAL_SCHEMA.

## Context & constraints
The ALPN must stay put while the rest of the protocol changes, so that a peer of another protocol digest is declined with a reason (D-HH3NYQT5LVTDT3SP) and not failed at connect. PROTOCOL_DIGEST (D-4Y4EBIKXBMFBDA77) is derived by source_digest (core/src/world/hash.rs) and declines any mismatch it sees.

### Origin
Promoted from backlog: B-WVOK6WUD2TFPMURT The ALPN's handshakeN is a hand counter, bounded by its golden test and the digest

### Why
The ALPN (mork/handshake2) is a hand counter, moved whenever the layout of Hello, Declined or the start of Announce changes. Its golden test (the_layout_a_peer_of_another_protocol_must_read_is_pinned_by_the_alpn) fails on a missed move, and the digest still declines a mismatched peer, so a collision costs a connect failure in place of a decline.

### Notes
- From task/protocol-digest (D-4Y4EBIKXBMFBDA77). Weigh deriving it, or record that the bound suffices.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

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
