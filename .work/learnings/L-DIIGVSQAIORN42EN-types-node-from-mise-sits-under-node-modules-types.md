---
date: 2026-12-12
read_if:
  - changing the JavaScript typecheck in the check or how @types/node is pinned
refs:
  - scripts/check.sh
---

# L-DIIGVSQAIORN42EN @types/node from mise sits under node_modules/@types, which tsc reads through --typeRoots

## Observation
With `@types/node` pinned in mise (the aube backend), `mise where npm:@types/node` holds it under
`node_modules/@types`. That folder is a type root that `tsc --typeRoots` reads as it is, so the check needs no
`npm install` and no `package.json` dependency for it.

## Why it matters
The pin stays in mise with the other tools, and the check works on a fresh clone with only `mise install`. It stops
being true if mise changes where its npm backend installs a package, which would show up as the JavaScript typecheck
failing to find Node's types.
