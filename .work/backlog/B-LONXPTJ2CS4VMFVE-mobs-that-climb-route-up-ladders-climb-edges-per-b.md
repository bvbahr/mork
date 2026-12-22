---
created: 2026-12-22
---

# B-LONXPTJ2CS4VMFVE Mobs that climb route up ladders: climb edges per body class

## Why
A ladder is climbed by any body whose habitus can climb (slice/ladder), but the walkability graph knows no ladders, so a mob with the ability would never choose one. No kind climbs today (D-5QXBUJ72AO4XZ4JQ), so nothing is missing in play until the first that does: a hunting kind, or people who live in the buildings.

## Done-when
- A pursuer of a climbing kind reaches a player up a shaft where steering alone fails, and zombie_1 beside it still does not
- The cost of a climb against a walk is content (`climb_cost`, the owner's preference)

## Notes
- The graph reads a ladder's top as air: a mob on an upper floor may stand on a top the graph says bears nobody.
- perf: climbing's cost a step is unmeasured, as only players climb. Measure it with the first climbing kind.
- Vaulting (B-5KNTTHYPVXJ4CNQU) needs edges per class too; whichever comes first brings them.
