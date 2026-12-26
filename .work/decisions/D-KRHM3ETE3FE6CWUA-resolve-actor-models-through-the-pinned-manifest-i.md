---
status: accepted
importance: structural
date: 2026-12-08
read_if:
  - you change actor model lookup, asset layout or doll clip selection
refs:
  - core/src/actors/manifest.rs#resolve
  - core/src/actors/manifest.rs#kinds
  - core/src/actors/manifest.rs#merge
  - tools/assets/src/main.rs
  - core/src/content/dolls.rs
  - tools/fixtures/reference.mjs
---

# D-KRHM3ETE3FE6CWUA Resolve actor models through the pinned manifest in both tools and runtime

## Context
The runtime formerly reconstructed mob paths from release layout while the asset tool maintained its own content shape. Dolls exposed the split: the same configured model could be accepted by one path and unavailable in the other.

## Decision
The placed manifest is the authority for whether an actor kind's configured model is a mob, a doll or a figure of mork's own, and which asset pack and files supply it. Every asset pack brings its own entries: the pinned skelly-assets release its trimmed list, each pack that mork bakes its own, and the placed manifest is all of them together. Fetch and runtime use the core's resolution rather than maintaining separate layout rules or a duplicate list of models: both resolve through `Manifest::kinds(&SharedContent)`, which judges doll coverage for both (a doll has its dolls.json entry, a mob and a figure none), so a fetch fails where a load would. `Manifest::resolve` no longer checks that a model's asset pack is listed; the one load's `ActorsContent::validate_against_assets` does. An unavailable or ambiguous model is an error, never a fallback figure.

## Why
One resolution contract keeps build-time acceptance and runtime loading aligned as assets evolve. The manifest owns asset identity and layout; typed per-kind dolls content (dolls.json) owns game clip selection, so neither needs to duplicate the other's choices.

## Consequences
Changing asset layout must preserve or deliberately update that shared resolution contract and its tests. The placed manifest is derived from the verified release and from packs whose bytes are pinned, not a separately authored authority. A pack may name only itself in its entries, and an id listed twice is refused, so that a pack of mork's own can't take the place of a release's model. The fixture generator reads the placed manifest by the same rule and changes with it.
