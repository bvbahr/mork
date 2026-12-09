---
date: 2026-12-09
read_if:
  - you keep a number that branches bump by hand
  - you merge two branches that both bump a version
refs:
  - core/src/announcement.rs
---

# L-QX5IJODVWULNBLJC Two branches that bump a counter to the same number merge cleanly in git

## Observation
MORK_API_VERSION had 15 collisions between parallel branches. In 10 of them both branches moved the counter to the same value, so git merged the line without a conflict, and twice the merge was committed with a stale number (751c35b, 534e43e). PROTOCOL_VERSION had 3 collisions, all of that kind.

## Why it matters
A hand counter fails silently exactly when it is needed: the merge looks clean. Derive the number from what it guards, or have the lead assign it at merge and check it. Both counters named above have given way to derived digests: MORK_API_VERSION to MORK_API_DIGEST (D-MCHY5XMDLE43RFHO), PROTOCOL_VERSION to PROTOCOL_DIGEST (D-4Y4EBIKXBMFBDA77). STRUCTURAL_SCHEMA has given way to STRUCTURAL_SCHEMA_DIGEST (task/schema-identity); WORLDGEN_VERSION is the last hand counter of an identity, kept safe by its golden pin (worldgen_is_pinned_across_builds), which turns two branches' bumps into a git conflict on the pin line.
