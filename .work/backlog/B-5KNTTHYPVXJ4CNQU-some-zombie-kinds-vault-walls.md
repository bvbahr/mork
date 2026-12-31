---
created: 2026-12-15
---

# B-5KNTTHYPVXJ4CNQU Some zombie kinds vault walls

## Why
The owner (sheet drive-calls/2026-12-15-horde-and-backlog.ask.json, horde-7): zombies climb neither ladders nor walls, but "at some point some will vault walls" (D-5QXBUJ72AO4XZ4JQ). A kind that vaults changes how safe a wall is, so it comes as a content ability of chosen kinds.

## Notes
- Mechanism: a body ability selected in content (D-ZCXI4AUT53R6AEKI), the movement mode it needs, and vault edges per body class in horde's walkability graph.
- One value of the mode's three wire bits is left since lying down took three (D-WVI7RZ4E2DOVIKAN): a vault can have it, or be a kind of climb.
- Horde builds no wall-climbing test kind (owner, 2026-12-16, drive-calls/2026-12-16-followups, horde-ladder-slice = drop-test), so proving a wall climber is this item's, with the first kind that vaults.
- Which kinds vault, and how high, is the owner's content call before a unit opens.
