---
created: 2026-12-24
---

# B-JSBMSEWSRYHXZM44 A departure follows from the tick alone, and a player who takes over their session keeps their character

## Why
When a player leaves, a worker's speed decides what happens in the world, and a player who takes over their own session may lose their character on the way. Both are wrong on main, read in the code at e7e49165 and not run:
- `take_asks` sees that the client has gone and takes the actor out, but `release` returns while any of the seat's answers is still `Queued` for a chunk thread. Only after that does it call `let_go`, which adds the time of play, and free the seat. So the time of play, which decides who may be replaced, and the tick on which the next can join both hang on a thread. A replay with other thread timing gives another world.
- A second join of the same player supersedes the first session and is put back to its gate. Once the first session is released, nothing marks the character or the seat as wanted. Gates are asked in an order that rotates, so a newcomer may come first. If every character's place is taken, `replaceable` may name this very character, if it has played least and less than content keeps one after. Then the player comes back to nothing.

It comes before the server lives on the table of map squares (slice/faceted-ground, PLAN.md, point 3), since a square that goes when a player leaves would shift the same tick again. It needs nothing of that and can land by itself.

## Done-when
- A replay with slow chunk threads gives the same world and the same moves when players leave and join, shown with an answer in flight
- A player whose second join takes over their first session keeps their seat and character, also with every character's place taken and a newcomer whose gate comes first
- A join that is given up while it waits leaves nothing held on the next tick

## Notes
- A design for it, not reviewed, is on branch task/square-table: PLAN.md of U-RGAS4H5MIQRXOR7W, "The parts that left", part 1. In short: knocks are read first, then departures free the seat and the character on that tick, and a player who is among the knocks has both held for them until they are let in or stop knocking. Only the lane's buffers wait for the threads.
- It changes `run_tick`, `admit_joins`, `admit`, `take_asks` and `release` in server/src/sim.rs and the marking in server/src/characters.rs, which milestone/horde changes meanwhile. Their lead sees it before it is built.
- D-76SZGSFVJWX72H5A (a seat being left) and D-PLHL4VJV6T22U665 (a freed actor's slot is held back) hold on.
- Built after bashing's steps 2 to 4 are on main, since they change run_tick too (the horde's lead, 2026-12-24). They read the design first. An actor whose last deed is unheard is due at once since the swings: the held-back slot has to go with that.
