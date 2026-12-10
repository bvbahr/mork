---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - 'a seat whose covered columns are walled to the world''s top (a pillar) spawns in the nearest column along x with room for the body, standing on its highest ground; never inside rock: a test with a pillar over the spawn column'
  - the search is bounded and its cost stays within the join's measured cost (about 52 us a join today); a world with no room in the bound declines or reports rather than placing in rock, tested
  - 'D-2A5WZM4ZFZPHHUAU amended by the lead from the branch''s report: the spawn column is the seat''s function unless walled; CI green on the branch'
---

# task/spawn-next-column

## Purpose
Never place a joining player inside a block: when the seat's column has no room for the body anywhere over the ground, try the next column along x that has room (owner, spawn-fetch sheet: pillar-fallback = next-column, spawn-no-wait comment).

## Scope
In: where a new player stands when its seat's column has no room for its box
(server/src/actors.rs#spawn_state, #search_columns), `stand` answering no room rather than the
world's floor (core/src/movement.rs#stand), a walled seat's join taking the next vacant seat, and
declined only when no vacant seat's search has room (server/src/gate.rs#Full::Walled,
server/src/sim.rs#Sim::admit, server/src/session.rs#join).
Out: a returning character (restored where it was left, in the first vacant seat); which surface a
spawn stands on (spawn-highest = keep-highest).

## Context & constraints
Since task/spawn-standing a new player stands on the highest solid voxel with room for its box over
the columns its box covers, found in the store and the seed at the join, no lower than the seed's
ground; with no room down to there (a pillar to the world's top in a covered column) it stood on
the world's floor, in rock. The search allocates nothing and reads only the store and the seed;
placement waits no tick (spawn-no-wait = place-at-once, "as long as we don't place them inside a
block").

### Design
- Which way, how far: the seat's column first, then the nearest along x, up x before down it at
  each distance (0, +1, -1, +2, -2, ...), no farther than `search_columns`: the box's width
  (2 reach + 1), which is the least that clears a pillar as wide as the box over the seat's column,
  and short of half way to the next seat's column. Both ways, since the nearest column with room is
  as often down x (a one-column pillar up x of the seat's is cleared one column down x, not three up).
  The bound comes from content (the habitus's radius, the seats' spacing), so no new value: the
  test set and the base set (spacing 32, radius 0.3 m) search 3 either side; the scenarios that
  crowd seats 4 apart search 1, 2 apart none. Seats put in one column (spacing 0) search the box's
  width and still end in one column.
- No room within the bound: `spawn_state` gives `None` and the join tries the next vacant seat, in
  seat order, the walled seat left vacant (owner 2026-12-10, walled-seat-0: next-seat,
  B-UZ6JVOUIAQ6NFHTB). Only when every vacant seat's search has failed, at most capacity.players
  searches, does the sim decline the join as `Full::Walled`, told to the client as
  `Decline::ServerFull` with the reason in its detail. Not a report while placing: any placement
  left would be in rock or out of the search's columns, and the owner's condition is never inside
  a block. ServerFull says what is true: no place for the player now, maybe later (once the build
  is cleared). No seat is taken, no actor and no character is made.
- Cost, as columns searched: a join whose seat's column has room searches that one, its box's 9
  voxel columns, exactly as before (the search stops at the first column with room), so the open
  join stays at ~52 us. A walled column adds one `stand` per column tried, over voxel columns
  shared between them and searched once each (a window of at most 3 x 9 x 9 kept on the stack,
  `WINDOW`): a pillar over the box's 9 columns tries 6 columns over 24 voxel columns; a wall over
  every searched column tries all 7 over 27, then declines.
- No two seats in one column: a seat searches fewer than half the spacing either side
  (2 x search < |spacing|), so the columns two seats may stand in never meet
  (no_two_seats_search_one_column).

## Next
Lead: review, CI, merge; amend D-2A5WZM4ZFZPHHUAU from Harvest.

## Evidence
- criterion 1: server/src/actors.rs#a_pillar_to_the_top_of_the_world_by_a_spawn_puts_the_player_in_the_nearest_column_with_room: pillars from the ground to the world's top over all 9 columns the box spans put seat 0 in the column 3 up x (the box's width), and one pillar in the column up x of the seat's puts it 1 down x; each at the position the unbuilt world gives that column (its highest ground), grounded, with nothing solid in its box or over it (stands_clear). core/src/movement.rs#an_actor_stood_by_a_pillar_to_the_top_of_the_world_stands_nowhere: `stand` gives `None`, never the world's floor, and stands clear beside the pillar.
- criterion 2, bound and decline: server/src/actors.rs#pillars_over_every_column_a_spawn_searches_leave_it_none (seat 0 has no spawn; seat 1, 32 up x, stands in its own column); server/src/sim.rs#a_join_whose_spawn_is_walled_to_the_top_of_the_world_takes_the_next_seat_or_is_declined (3 seats, seats 0 and 1 walled: the first join is admitted to seat 2, seats 0 and 1 stay vacant; the second, with only walled seats vacant, is answered `Full::Walled` at the tick it is taken, no actor spawned for it); no_two_seats_search_one_column (spacings -40..=40); the_widest_box_content_allows_covers_the_columns_the_spawn_search_keeps (the widest box's search fills `WINDOW` exactly).
- criterion 2, cost: the open join searches one column, as before. Measured on deb15 (dev profile, which builds core and server at opt-level 2; load ~7-9): one pillar 0.52 ms (3 columns tried), a box-wide pillar 1.06 ms (6), a walled seat 1.50 ms (7, declined); spawn-standing's one-pillar case was 0.26 ms (1 column, to the floor). No wall-clock assertion. A release run was not taken: the build host's /home filled (53 MB free) while it built, and its output was removed. Next-seat: a join declined with two vacant seats both walled took a tick of 2.1 ms (dev profile, printed, no assertion), the two searches and the tick's other work; a walled join costs one seat's search (~1.5 ms) per walled vacant seat, so with capacity.players 8 and seven walled seats vacant, about 10 ms, past the 8 ms tick (see the perf Harvest item).
- tests (dev profile, deb15, after next-seat): `cargo build --workspace --tests` and `mise run check` (26 s of 60) clean; mork-core `test(stand)` 7/7; mork-server `test(spawn) | test(pillar) | test(no_two_seats) | test(widest_box) | test(a_join_whose_spawn) | test(a_joining_player_stands) | test(roof_at_the_top) | test(spawn_row) | test(gate) | test(join) | test(seat) | test(character) | test(declin)` 58/58 (the night and scenario spawn-kit tests, the gate's and the returning-character joins among them); `dev-proc check` ok. The suite and CI are the lead's.
- Merged c9adde8a. Merged-branch suite on deb15 green (105 s, unjudged: not under the lock); CI 48559052439 green on both jobs at bb8c828b (drawn steps 76 s of 105). The earlier run 48557436453 failed only on the known heap flake (B-NX7QXJ3SLDLTOPVP).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision (D-2A5WZM4ZFZPHHUAU, amended in place by the lead): Decision: '...seats spawn in columns spaced by a content value along x (0 lets scenarios stack them); a seat whose column has no room for the player's box over its ground stands in the nearest column along x with room, up x first, no farther than the box's width and short of half way to the next seat's column, and a join that finds none tries the next vacant seat, and is declined only when none has room.' Why, add: 'The search is bounded by content already there (the box, the spacing), so it costs a few columns at most and no two seats meet; trying the next vacant seat keeps one walled seat from closing the server to new players (owner 2026-12-10, walled-seat-0: next-seat); declining is the only answer that never places a player in rock.' Consequences, replace the spawn-standing bullet's tail ('except where no covered column has room ... open owner calls') with: 'A spawn column is a function of the seat unless the seat's column is walled to the world's top: then the nearest column with room within the seat's search (server/src/actors.rs#search_columns); a seat with none stays vacant and the join takes the next vacant seat with room, or is declined when no vacant seat has any (Full::Walled, told as ServerFull), at most capacity.players searches. Which surface to stand on stays the highest (owner, spawn-fetch: keep-highest, revisit in a real world).' Refs add server/src/actors.rs#search_columns, server/src/sim.rs#Sim::admit and server/src/gate.rs#Full::Walled.
- [x] backlog (B-UZ6JVOUIAQ6NFHTB, dropped as done at merge): walled seat 0 declining every new join is answered (owner 2026-12-10, walled-seat-0: next-seat) and done on this branch: a walled seat stays vacant and the join takes the next vacant seat with room (server/src/sim.rs#Sim::admit, tested by a_join_whose_spawn_is_walled_to_the_top_of_the_world_takes_the_next_seat_or_is_declined). Close it at merge.
- [x] backlog (B-YIFTV4QNLUXLC2ON, filed by the lead with the next-seat figure in its Notes): done: the search's cost counted in columns and measured (open join unchanged, one search of 9 voxel columns; walled worst 7 columns over 27 voxel columns, 1.5 ms on deb15 at opt-level 2 under load). Not done: a walled column is descended a box's height at a time, re-reading its covered columns, about 0.2 ms each; a column known to have no gap of the box's height above its seed ground could rule out every later column that covers it, cutting the walled case to about the first column's cost. Gap: backlog item, performance work, so that a walled seat's declined joins (up to the gates a tick takes) stay well inside the 8 ms tick. Next-seat multiplies it: a join tries every walled vacant seat, ~1.5 ms each, so seven walled seats are ~10 ms for one join, and several joins in a tick more; the rule-out above, or a per-tick budget of seats searched (a join over it put back at its gate for the next tick), would bound it. No measured run on the reference machine.
- [x] process (answered by the owner's tidy-reminder SessionStart hook, 2026-12-10, and the lead's prune at each integration): the build host's /home filled (0 bytes free) during this unit, from 11 dead build folders (69 GB) whose worktrees were gone: a release build and then the workspace build failed on it. The coder removed its own release output (715 MB) and ran `mise run prune-builds --remove`, which removed the 11 dead folders (0 unknown), to build at all. Prune runs at each merge; it fell behind with three agents' worktrees ending between merges, so the drive could prune when a subagent ends, or a build could check for free space first.

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 a walled seat stands in the nearest column along x with room within its search (the box's width, short of half way to the next seat), or the join is declined (Full::Walled); `stand` no longer stands on the world's floor
- 2026-12-10 owner 2026-12-10, walled-seat-0: next-seat (B-UZ6JVOUIAQ6NFHTB): a walled seat stays vacant and the join tries the next vacant seat, declined as Full::Walled only when every vacant seat's search fails
- 2026-12-10 phase execute → finalize
