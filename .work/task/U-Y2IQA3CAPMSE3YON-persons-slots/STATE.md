---
phase: initialize
parent: U-F2JVAWLZO5JJKX42
owner:
  - BR
  - claude
created: 2026-12-27
success_criteria:
  - With no places for persons in content, the existing tests of the sim, the hordes and the save pass unchanged
  - A person's slot is free for them on the tick they ask, also within the hold of its last body, while players and mobs use up every other slot, and nobody else is ever given it
  - Actors of the player's kind in the persons' slots change no herd's coming out or folding, no hunter's look, and no order among near players and hunters in what a client is told
  - The block's exact-size tests hold with the persons' slots in them, and content whose players and persons don't fit its actors is refused at load by field
---

# task/persons-slots

## Purpose
Each person has a slot in the actors' table that is always theirs, and the server tells a player from a person by the
slot. Coming out and folding (task 3 of the slice) stands on both.

## Scope
In ("A slot of their own" and "Who counts as a player" in the slice's DESIGN.md):
- `world.society.capacity.persons` in content, none in the base game
- the persons' range at the end of `ActorTable`, a spawn that names its slot, and `vacancy` kept to the slots before it
- the mobs' room: actors − players − persons (`core/src/content/server.rs#mob_room`)
- the three places that go by the actor's kind: `herds/unfold.rs#PlayerPositions::gather`, `sim.rs#take_looks`,
  `sim.rs#tell`
- the comment on `ActorTable`, and D-PLHL4VJV6T22U665, D-WVI7RZ4E2DOVIKAN and D-SRAKWAAKX66M42PW, which say that every
  slot is held and what room the mobs have

Out: rows, days and ways (persons-step); bodies that come out and fold, and the tests on the wire (persons-walk). The
tests here put an actor into a person's slot themselves.

## Context & constraints
- milestone/horde's lead has agreed to the change and sees the diff before it goes in, and any change to `Looks` first.
- What it finds on main since d191b587d (D-G7T6KRHCL4YTRXLC), read again on 2026-12-27:
  - `admit` asks `vacancy` before it makes a character and spawns after it. So `vacancy` and `spawn` go by the same
    slots, those before the persons' range.
  - `Sim::spawn_for_desk` refuses a mob while any seat is `Seat::Held`. It asks `mobs.has_room` first, which the new
    mobs' room changes. The persons' slots need no such refusal, as nobody waits for one of theirs.
  - A freed slot is held back as before, and `vacate_seat` frees the player's on the tick that sees them gone.
  - The tests in `server/src/sim/leaving.rs` and `herds/unfold_tests.rs` fill the table to its last slot, so they are
    among those that must pass unchanged with no places for persons.
- A slot may be used again within its hold only because a body stays out for longer than that hold. This task gives the
  slot, and persons-walk keeps to the stay.
- `vacancy` runs on each spawn, so what it costs is on the Harvest's `perf:` line.

## Next
Goes to a coder once milestone/horde is finished, as nothing of this milestone compiles before that.
The engine's lead sees the design before any code, as it changes how actors are laid out.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
