---
phase: finalize
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - A replay with slow chunk threads gives the same world and the same moves when players leave and join, shown with an answer in flight
  - A player whose second join takes over their first session keeps their seat and character, also with every character's place taken and a newcomer whose gate comes first
  - A join that is given up while it waits leaves nothing held on the next tick
---

# task/leave-and-rejoin

## Purpose
When a player leaves, the tick alone decides what happens in the world, and not a thread's speed. And a player who takes over their own session, as after a lost connection, never loses their character to somebody else on the way.

## Scope
In: how the server takes a player out, frees their seat and lets their character go, and in which order it answers joins on the same tick.
Out: the table of map squares, though this comes before the server lives on it; what a full server tells a stranger; when a character may be replaced.

## Context & constraints
- Both faults are on main, read in the code at e7e49165 and not run. DESIGN.md says where. The first test for each shows the fault before it is mended.
- It comes before the server lives on the table (slice/faceted-ground, PLAN.md, point 3), since a square that goes when a player leaves would shift the same tick again. It needs nothing of the new ground, so it can land by itself and need not wait for bashing's first version as the ground does.
- It is built after bashing's steps 2 to 4 are on main, since those change `run_tick` too (the horde's lead, 2026-12-24). They see the design before it is built.
- D-76SZGSFVJWX72H5A (a rejoin after an orderly end is let in) and D-PLHL4VJV6T22U665 (a freed actor's slot is held back) hold on. With the swings, an actor whose last deed is unheard is due at once, and the held-back slot has to go with that.

## Next
Closed once this is committed.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
On task/leave-and-rejoin, commits 51550bf01 (departures by the tick) and 689f771cd (the hold), with tests in server/src/sim/leaving.rs.
- Both faults shown first, on main's sim at f327186b5: the replay's two runs parted after tick 3, and the newcomer had the character.
- Replay with an answer under way: `a_replay_with_an_answer_under_way_gives_the_same_world_whenever_the_thread_finishes_it`. It fails when a departure waits for a `Queued` answer.
- Second join keeps seat and character: `a_second_join_keeps_the_seat_and_character_from_a_newcomer_whose_gate_comes_first`, and `a_player_coming_back_has_the_first_free_slot_ahead_of_a_newcomer_and_a_horde` with no actor's slot free. Both fail with the hold taken out.
- A join given up holds nothing on the next tick: `a_join_given_up_holds_nothing_on_the_next_tick_and_passes_its_hold_to_nobody`. It fails when no hold is ended (the desk's spawn is refused as held).
- The other rows, each seen to fail: held longest first (the order taken out), two gates (the hold taken out), the desk (its refusal taken out), damaged blocks (a held seat keeps its cracks).
- Merged as d191b587d on 2026-12-27: the reviewer found it sound with no findings, the local gate passed on the squash commit, and main's CI run 52024016057 is green on Linux and Windows.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] dropped (no learning: nothing was measured; the bounds are in the closing commit): perf: a tick adds one pass over the gates (already made), a pass over the seats for departures, and for each knock a scan of the seats (at most 64) to find a hold; the knocks list is sized at start, and the allocation test passes. Not measured, as none of it grows with the world.
- [x] learning (recorded): a module test that names a test content set or an asset needs `scripts/content.sh` and `mise run assets` in a fresh worktree; `mise run setup` does neither.
- [x] decision (recorded): a departure is whole on its tick, and a seat is held while the player's own knock goes on.
