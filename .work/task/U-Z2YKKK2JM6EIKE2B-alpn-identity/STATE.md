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
- **The premise of (b) does not hold today.** The old test pinned `ALPN` on one line and each layout (widths, Hello, Declined, the Announce prefix) on lines of its own. Two branches that bump to handshake3 for different layouts edit the `ALPN` lines identically, which git merges, and their layout lines are apart: a git experiment (scratchpad alpn-merge, Hello changed on one branch, the Announce prefix on the other) merged with exit 0 to one handshake3 that names a third layout. Only changes to adjacent lines (Hello and Declined) conflict. So "the golden pin bounds it, as WORLDGEN_VERSION's does" was false: WORLDGEN's pin is `(WORLDGEN_VERSION, fold)` on one line, so two bumps with different outputs edit the same line differently.
- **What a peer of an older build sees.** Under every answer the same, except in a collision: the ALPN equal and the digest different, it is declined with a reason (D-HH3NYQT5LVTDT3SP); the ALPN different, the connection fails, which a player cannot tell from an unreachable server. A collision puts two layouts under one ALPN: the peer misreads Hello or the Announce prefix, so it fails the session or declines with a wrong reason; the digests still differ, so it is never admitted. Deriving from source (a) adds a case: any edit of the handshake file, a comment included, moves the ALPN, so builds that would have been declined with a reason fail to connect instead.
- **The records.** D-HH3NYQT5LVTDT3SP puts the ALPN beneath the digest: it names only what a peer needs in common to be told no, and must stay put while the protocol changes, so that skew is a decline. D-4Y4EBIKXBMFBDA77 makes the digest the wire's identity and leaves the ALPN a counter (backlog). L-QX5IJODVWULNBLJC says derive, or check at merge, and keeps WORLDGEN_VERSION a counter because its one-line pin turns bumps into a conflict.
- **(a) derive from a file of the handshake layouts.** Hello, Declined and Announce are arms of the one `Message` enum, sharing `Tag`, encode and decode; moving their layout to a file of its own splits the codec in two for three messages. A source digest over that file moves on comments and refactors that leave the bytes alone, the reverse of what the ALPN is for. Rejected.
- **(a') derive from the encoded bytes at run time** (`mork/handshake-<fold of the samples>`): no counter and no spurious moves, but it puts sample messages into production code to name a layout that has moved once, and turns a readable name into a hash. The collision it removes is closed as well by (c) at no run-time code. Not taken.
- **(c), taken: keep the counter, pin it as WORLDGEN_VERSION is pinned.** The test folds the widths, Hello, Declined and the start of Announce (with a fixed digest whose bytes all differ) into one value and asserts `(ALPN, value)` on one line. A missed move fails as before; two branches' bumps for different layouts now edit that line differently and conflict (scratchpad alpn-merge-pin.sh: exit 1, conflict on the pin line). It is one way per thing: a hand counter that must stay put while its source changes is pinned beside a fold of its output; a counter that may move with its source is a source digest.


## Next
Merge origin/main in once batch30 lands; then the lead reviews and finalizes.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1: Notes weigh (a), (a'), (b) and (c). scratchpad alpn-merge (old test's shape): two handshake3 bumps, Hello changed on one branch and the Announce prefix on the other, merge with exit 0. scratchpad alpn-merge-pin.sh (new shape): the same bumps conflict on the pin line, exit 1.
- Criterion 2: core/src/protocol.rs: ALPN's doc says it is a counter raised with the value its test pins; the test asserts (ALPN, fold) on one line, value 5_653_851_168_094_881_314. Local: cargo test -p mork-core --lib protocol:: 23 passed. Mutations seen to move the pin: Hello's digest written big-endian, MORK_BUILD_ID_BYTES 20 to 21: both fail the test (L-6DHJHC7BSF6ZVBJG).
- Criterion 3: CI 48250810522 (ci.yml, linux and windows) green on task/alpn-identity at 0ae89074.
- Criterion 4: Harvest holds the decision, the replacement text for D-HH3NYQT5LVTDT3SP and D-4Y4EBIKXBMFBDA77, the addition to L-QX5IJODVWULNBLJC and the perf line; B-WVOK6WUD2TFPMURT was consumed into this unit.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: The ALPN stays a hand counter, pinned on one line beside a fold of the layout it names, as WORLDGEN_VERSION is. Read if: you change Hello, Declined or the start of Announce, or the ALPN; you keep a number that branches bump by hand. Refs: core/src/protocol.rs#ALPN, core/src/protocol.rs#the_layout_a_peer_of_another_protocol_must_read_is_pinned_by_the_alpn. Context: the ALPN (mork/handshake2) names the layout of Hello, Declined and the start of Announce; its test pinned the ALPN on a line apart from the layout's, so two branches that bumped it to the same name for different layouts merged cleanly (a git experiment, task/alpn-identity). Decision: the ALPN stays a counter; its test folds the announcement's field widths, a Hello, a Declined and the start of an Announce (a fixed digest whose bytes all differ) into one value and asserts (ALPN, value) on one line, so a missed move fails and two branches' bumps for different layouts meet in a git conflict on that line, whose merged layout takes a name past both. Why: the ALPN must stay put while the rest of the protocol changes, so that skew is declined with a reason (D-HH3NYQT5LVTDT3SP); a digest of a source file of the handshake's layouts would move on comments and refactors, turning declines into connect failures, and would split the one Message codec for three messages; a fold of the encoded bytes at run time would put sample messages into production code to name a layout that has moved once. Consequences: resolving the conflict still needs a person to pick the next name, as WORLDGEN_VERSION's does; mork's rule is now one: a number that may move with its source is a digest of it (MORK_API_DIGEST, PROTOCOL_DIGEST, the structural schema), and a hand counter that must stay put while its source changes is pinned on one line beside a fold of its output (WORLDGEN_VERSION, the ALPN). No run-time cost: test only.
- [ ] decision: D-HH3NYQT5LVTDT3SP, Consequences, replace "now only when the layout of the first messages moves it (backlog)" with "now only when the layout of the first messages moves it, which its one-line pin holds (D-<the decision above>)".
- [ ] decision: D-4Y4EBIKXBMFBDA77, Consequences, replace "- The ALPN (mork/handshake2) is still a hand counter, pinned by its own golden test and bounded by the digest (backlog)." with "- The ALPN (mork/handshake2) stays a hand counter, pinned on one line beside a fold of the layout it names, and bounded by the digest (D-<the decision above>)."
- [ ] learning: L-QX5IJODVWULNBLJC, Why it matters, append "A pin bounds a counter only when the counter and the fold of what it guards share one line: the ALPN's test pinned them on separate lines, and two branches' bumps for different layouts merged cleanly in an experiment until they were put on one (task/alpn-identity)." and add ref core/src/protocol.rs#the_layout_a_peer_of_another_protocol_must_read_is_pinned_by_the_alpn.
- [ ] perf: no performance surface: the change is a test and a doc comment; the ALPN is the same compile-time constant, and no message, connection or build step changed.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 Chose (c): the ALPN stays a counter, pinned on one line beside a fold of its layout, as WORLDGEN_VERSION is.
