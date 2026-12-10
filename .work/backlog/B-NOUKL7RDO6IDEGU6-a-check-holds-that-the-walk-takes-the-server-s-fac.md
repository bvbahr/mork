---
created: 2026-12-10
---

# B-NOUKL7RDO6IDEGU6 A check holds that the walk takes the server's facing at the join

## Why
The walk takes the server's facing once, at the join (client/src/walk.c#walk_step), and nothing tests it: if the seed is dropped, every rejoin's first input snaps the kept facing to 0 and every check still passes. walk_step needs a core, so unit-test cannot reach it today (overarching review 33, finding 2; task/mouse-look's verify V1).

## Notes
Either the headless client reports its facing and a rejoin scenario compares it with the one it left, or the seed is split from the send so unit-test reaches it.
