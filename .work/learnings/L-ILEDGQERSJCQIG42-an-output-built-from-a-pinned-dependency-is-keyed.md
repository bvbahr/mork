---
date: 2026-12-09
read_if:
  - you add a writer to the third-party store
  - you change scripts/env.sh, vendor.sh, embed.sh or ui-analyze.sh
refs:
  - scripts/env.sh#dep_identity
  - scripts/ui-analyze.sh
  - scripts/build.sh
---

# L-ILEDGQERSJCQIG42 An output built from a pinned dependency is keyed by the folder it was built from, not the commit alone

## Observation
The Luau analyzer was keyed in the third-party store by the pin's commit alone, while its sources came from `dep_dir luau`, a folder named by commit and paths. A change to the pin's paths alone would have reused an analyzer built from other sources. vendor.sh escaped only by accident: its key spelled out the source paths, while build.sh handed it the bare commit. Now every output built from a pinned dependency names its sources by `dep_identity` (the folder's name in the store), and embed.sh keys on the file's bytes.

## Why it matters
A key that misses an input passes on a warm host, where the old output is found, and fails or misleads on a cold one. A new store writer keys by `dep_identity` or by content, never by the commit alone.
