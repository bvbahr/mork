---
date: 2026-12-04
read_if:
  - you write or check a UI mod's script
  - you change the UI types
refs:
  - content/ui/types.luau
  - scripts/ui-analyze.sh
  - client/tests/ui-rejects/direct_screen.luau#ui
---

# L-QFXQO7FVRYRW3G25 luau-analyze holds a node to its shape only where the return type names the node

## Observation
- A union of a node and an unrestricted list of nodes lets luau-analyze accept a malformed tagged node as a list with no numeric entries. Requiring the list to have no tag closes that route through `types.Screen`.
- A comparison of the stage with a string no stage has is not caught at all.

## Why it matters
The analyzer is what holds a mod to the view model before it runs (D-XWZZ4ZLC54CTEBWR), so mods build nodes in Node-typed functions, and the host still refuses what the analyzer lets through.
