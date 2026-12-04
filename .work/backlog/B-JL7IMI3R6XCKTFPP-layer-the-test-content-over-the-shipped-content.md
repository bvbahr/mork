---
created: 2026-12-04
---

# B-JL7IMI3R6XCKTFPP Layer the test content over the shipped content

## Why
TODO: the need or problem, and who has it.

## Notes
scripts/test-content holds copies of assets.json and actors.json that can drift from content/; the handshake's skewed folder already lays only its differences over a copy of the shipped content. visit.c also reports OtherContent as the generic spec refusal; give it its own line.
