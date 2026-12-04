---
date: 2026-12-04
read_if:
  - you generate fixtures or test data from another repo
  - you pin a reference release
refs:
  - spike/actors/fixtures/reference.mjs
---

# L-FGWD3Z5VANC4GUEC Fixtures come from a build the pipeline makes from the pinned reference, never from a reference checkout's ignored build output

## Observation
- The actor fixtures were first generated from skelly-assets' git-ignored built/ folder on this host, which predated the pinned v0.16.0. The checkout sat at the right tag, every check passed, and a breaking content change (grouped clip paths) stayed hidden until another host built fresh.
- An ignored build folder survives checkouts, so a tag check proves nothing about it; the same holds for generated sources such as Jsonnet twins, and for a fixture set kept between runs.

## Why it matters
Conformance against stale reference output is worse than none: it reports agreement with something nobody ships. Building from the pinned source, verifying generated files against it, and refusing a kept set whose reference commit or generator digest differs make the pin mean what it says.
