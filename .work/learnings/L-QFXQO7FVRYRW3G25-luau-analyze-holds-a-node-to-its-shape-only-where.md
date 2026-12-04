---
date: 2026-12-04
read_if:
  - you write or check a UI mod's script
  - you change the UI types
refs:
  - content/ui/types.luau
  - scripts/ui-analyze.sh
---

# L-QFXQO7FVRYRW3G25 luau-analyze holds a node to its shape only where the return type names the node

## Observation
- luau-analyze does not hold a table literal returned straight as `types.Screen` (a union of a node, a list of nodes and false) to the node's shape; it does when the function's return type is `types.Node`.
- A comparison of the stage with a string no stage has is not caught at all.

## Why it matters
The analyzer is what holds a mod to the view model before it runs (D-XWZZ4ZLC54CTEBWR), so mods build nodes in Node-typed functions, and the host still refuses what the analyzer lets through.
