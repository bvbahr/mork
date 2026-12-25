---
status: accepted
importance: structural
date: 2026-12-07
read_if:
  - you add a block property, or store or cache something derived from one
  - you decide whether a look belongs to the server's content or the client
refs:
  - core/src/world/block.rs
  - core/src/identity.rs
  - core/src/content/blocks.rs#feed_structural
---

# D-4LRBHAGACUTIZZP6 A block's emission, solidity, colour and slopes are tunable shared content; its opacity and shape are structural

## Context
Emission was fed into the structural identity though nothing stored depends on it, and block colours were local to each client in a table naming the code's blocks, so a block added by content had no colour. The owner chose on the 2026-12-07 content sheet.

## Decision
Opacity is structural, since stored column heights follow it. So is the shape, since the mesh, the light and collision of a stored voxel follow it. Emission, solidity, colour, the ramp length and the slopes a block takes are tunable values of its shared entry: a voxel's own ramp mode is stored apart from them. So is its toughness, as the damage a block has taken is never saved.

## Why
D-2SMYAVH65PNJUJ37 makes structural what stored data depends on; light is derived and never stored (D-X64KZJS6PXJEYSZI). A block is complete in one entry and looks the same on every client, as actors already do; a local table with a fallback colour would be a silent default.

## Consequences
A retune no longer refuses a save, but still changes the full digest, so a joining client fetches the retuned content into its cache rather than playing what it held (D-HH3NYQT5LVTDT3SP, D-J6WNW7CWF5FMQ7CZ). Nothing keyed by the structural identity may hold data derived from a tunable. A solidity retune can leave a saved character inside a block, which the save's restore must handle. A player's own look is a later override, not a second source.
