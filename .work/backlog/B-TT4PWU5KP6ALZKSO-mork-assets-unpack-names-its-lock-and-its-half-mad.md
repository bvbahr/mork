---
created: 2026-12-09
priority: '3'
---

# B-TT4PWU5KP6ALZKSO mork-assets unpack names its lock and its half-made folder by the whole destination name

## Why
tools/assets/src/unpack.rs derives the lock and the half-made folder with Path::with_extension, which replaces an extension: unpacking into art.v2 locks art.lock and removes a sibling art.partial, not art.v2.partial. Its doc, env.sh and D-6APLHSJFZUOZ2F3A say <dir>.lock.

## Notes
- From overarching review 17. Latent: every caller passes $out/assets.
- Use Path::with_added_extension (toolchain 1.99.1) for both, and in the test.
- Test: unpacking into a dotted folder leaves a sibling <stem>.partial alone and locks <dir>.lock.
