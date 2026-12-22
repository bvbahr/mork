---
created: 2026-12-22
---

# B-WGPKSIYRUQSFUJPQ Whether a zombie's wandering gives away the secret seed

## Why
A mob wanders by a stream seeded from the secret seed (`WanderStream::for_mob`), without a step that cannot be undone, and a client sees where the mob goes. Nobody has shown that the seed can be worked out from that; it is a concern, not a finding (D-FM5HROUS7T3JWQNK).

## Done-when
- Either it is shown that what a client sees does not give the seed away, or the stream is seeded through a one-way hash.

## Notes
From slice/widen, 2026-12-22.
