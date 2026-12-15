---
created: 2026-12-15
---

# B-5KNTTHYPVXJ4CNQU Some zombie kinds vault walls

## Why
The owner (sheet drive-calls/2026-12-15-horde-and-backlog.ask.json, horde-7): zombies climb neither ladders nor walls, but "at some point some will vault walls" (D-5QXBUJ72AO4XZ4JQ). A kind that vaults changes how safe every wall is, so it comes as a content ability of chosen kinds, not of zombie_1.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- Mechanism: a body ability selected in content (D-ZCXI4AUT53R6AEKI), the movement mode it needs, and vault edges per body class in horde's walkability graph.
- A climb movement mode takes the spare value of the mode's two wire bits (D-WVI7RZ4E2DOVIKAN); horde's ladder slice may take it first, so a vault mode must fit beside it.
- Horde's plan once had a test kind prove wall climbing; it left horde with this item.
- Which kinds vault, and how high, is the owner's content call before a unit opens.
