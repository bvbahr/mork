---
created: 2026-12-09
priority: '3'
---

# B-5HU4C6VACFLMA4PG The fixtures' keep rule covers the reference rows their manifest records

## Why
gen.mjs writes reference.pin's labels and commits into the fixtures' manifest, but fixtures.sh keys and keeps a set on the commits alone, and its generator digest does not read the pin. A label-only change to the skelly row (a branch to a tag at the same commit) keeps a set whose manifest names the old label.

## Notes
Add reference.pin to the generator digest in scripts/fixtures.sh; a label-only change then changes `--key` and remakes a kept set. The skelly-assets label is already covered through assets/skelly-release.json (tools/assets/tests/pin.rs). From overarching review 21.
