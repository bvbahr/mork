---
phase: finalize
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-28
success_criteria:
  - placing a player (join, rejoin, respawn) and a mob on the new ground allocates nothing after the start, shown by the counted window of `server/tests/allocation.rs` on new ground
  - it is done before the new ground goes to main
---

# task/placing-room

## Purpose
On the new ground, standing a player or a mob takes room that was set aside at the start, as everything else in play does (D-PSG42SGCEEZ762OS).

## Scope
In:
- the room `StoreFacetGround` (`server/src/actors.rs`) works in: lent by the simulation, sized at the start, counted in the memory the server says it needs
- a chunk of the search's box is made when the search first asks for it, so that a rejoin whose search falls back on the whole height doesn't make every chunk of the columns at once
- a counted window on the new ground: join, rejoin, respawn, a mob the desk places
Out:
- where anybody is stood: every place stays what it was
- main's own ground
- how a square or a chunk is made

## Context & constraints
- A body is at most 4 m wide, so with the voxel past its reach one tried column looks at two chunks each way at most, and a whole search, which tries columns along x, at three by two, over a world 128 chunks high; a rejoin's first look is three chunks along each axis.
- It is built on task/placing-room, from task/building-plans, and merges there.
- The suite has 158 s and is close to it, so the new window is to cost a second or two (D-4DCUEZRCVRYPM5K4).

### Origin
Promoted from backlog: B-TWSXOT5KOSO4GAW2 Placing a player or a mob on the new ground allocates in play

### Why
On the new ground, a player who is let in or respawns and a mob the desk places are stood by `StoreFacetGround` (`server/src/actors.rs`). For each placement it takes a chunk's scratch, a `BTreeMap` of the chunks' ground and the search's cells from the heap, on the sim's thread and in play. The project's rule is that pools are sized from declared capacities and nothing is allocated after the start. Found by the review of task/squares-in-sim's step 5a; older than that step.

### Done-when
- placing a player (join, rejoin, respawn) and a mob on the new ground allocates nothing after the start, shown by the counted window of `server/tests/allocation.rs` on new ground
- it is done before the new ground goes to main



## Next
Nothing: merged into task/building-plans at 9488a1796, and closed.

## Evidence
- **Nothing is allocated:** `placing_a_player_and_a_mob_on_new_ground_allocates_nothing_on_the_sim_and_generation_threads` counts a new player, one who comes back, one who comes back into a block, and a desk mob; on the old code the sim allocated 16 times in it. The server has no respawn in play yet; it would go by the same functions.
- **Every place is what it was:** old against new over 2,640 places (three body sizes, plants on and off, village, edits, whole height, world's edges, squares missing), each by spawn, rejoin and mob restore: no difference in state or tally. The comparison isn't committed.
- **Chunks made,** before and after: join 4 and 4, mob 2 and 2, rejoin to a clear place 27 and 2, into a block 31 and 6, a column solid to the world's top 283 and 258. The room is 2,588,672 bytes, counted.
- **Review:** astra, nothing at medium or above (`briefs/placing-room-review-astra.md` on the shelf); its one low finding, a comment, is mended.
- **Gate** passed at 68a0385b4 (3316 tests), merged into task/building-plans at 9488a1796 with the same tree. The new tests take about 1.3 test-seconds.

## Harvest
- [x] backlog: a placement in a column built to the world's top takes a whole tick (recorded)
- [x] backlog: nothing holds the new ground's declared memory to what a whole block takes (recorded)
