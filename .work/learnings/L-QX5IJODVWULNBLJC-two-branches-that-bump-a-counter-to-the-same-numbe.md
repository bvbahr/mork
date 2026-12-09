---
date: 2026-12-09
read_if:
  - you keep a number that branches bump by hand
  - you merge two branches that both bump a version
refs:
  - core/src/protocol.rs#the_layout_a_peer_of_another_protocol_must_read_is_pinned_by_the_alpn
  - core/src/announcement.rs
---

# L-QX5IJODVWULNBLJC Two branches that bump a counter to the same number merge cleanly in git

## Observation
MORK_API_VERSION had 15 collisions between parallel branches. In 10 of them both branches moved the counter to the same value, so git merged the line without a conflict, and twice the merge was committed with a stale number (751c35b, 534e43e). PROTOCOL_VERSION had 3 collisions, all of that kind.

## Why it matters
A hand counter fails silently exactly when it is needed: the merge looks clean. Derive the number from what it guards, or have the lead assign it at merge and check it. Both counters named above have given way to derived digests: MORK_API_VERSION to MORK_API_DIGEST (D-MCHY5XMDLE43RFHO), PROTOCOL_VERSION to PROTOCOL_DIGEST (D-4Y4EBIKXBMFBDA77). STRUCTURAL_SCHEMA has given way to STRUCTURAL_SCHEMA_DIGEST (task/schema-identity); WORLDGEN_VERSION and the ALPN's handshakeN (D-4AKEMTYWHOHIXSMO) are the hand counters left, each kept safe by a golden pin that holds the counter and a fold of its output on one line (worldgen_is_pinned_across_builds, the_layout_a_peer_of_another_protocol_must_read_is_pinned_by_the_alpn), which turns two branches' bumps into a git conflict on that line. A pin bounds a counter only so: the ALPN's test once held them on separate lines, and two branches' bumps for different layouts merged cleanly in an experiment (task/alpn-identity).
