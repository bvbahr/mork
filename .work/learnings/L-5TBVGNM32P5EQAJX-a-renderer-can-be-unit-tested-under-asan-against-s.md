---
date: 2026-12-23
read_if:
  - you test how a client renderer is made, dropped or made again
  - a GPU leak or a failure half way through making a renderer needs a test
refs:
  - client/src/actors_scene_test.c
---

# L-5TBVGNM32P5EQAJX A renderer can be unit-tested under ASan against stand-in sg_ functions that track what is live

## Observation
Linked against stand-in `sg_*` functions that count the live resources and can fail at any one of them, the real scene and renderer run in unit-test with no window and no GPU. That reaches what a window run does not: a resource left behind by a remake, and a refusal at each step of the making.

## Why it matters
Both faults this found, a palette read past its end and meshes kept from other content, showed only when a session was joined after another, which no window run does with other content.
