---
phase: initialize
parent: U-HLJBDN6AJI7YF3GW
owner:
  - BR
  - claude
created: 2026-12-26
success_criteria:
  - One day of the test course, run once with a player beside each person and once with nobody near, has each person at the same spot and step at every full hour, and no arrival differs by more than 5 s
  - A role with steps on some days of a cycle only is at the step a schedule written by hand says, through two cycles, by ticks and by hours alike and over a restart
  - Over 1,000 times out and back no person ever has two bodies, no body is without a row, and with every body out beside folding hordes whoever must come out finds a slot on that tick
  - A player who joins at 2, 10 and 60 m from a person, after a restart too, has them in the first word of actors they get, and beside the horde's standing load is told of 64 within a second
  - 'A trip goes on over a stop and start of the server: unseen with the same rows bit for bit at the same game time, and held up by a wall on the near side of it, arriving once when it is gone or giving up after content''s time'
  - Every watched trip of the course arrives, around a corner and through a doorway
  - Bodies are taken for nobody's player, so hordes come out and fold, hunters look, and clients rank near players and their hunters as without them, and beside a full horde a close hunter's word gets at most 2 ticks older at the 99th percentile
  - 64 bodies in one player's interest hold the standing 8 ms tick on the reference machine, and what a cut costs is measured with 1 MB more of tables
  - The owner has seen a day of it on the demo server
---

# slice/one-day

## Purpose
Somebody the server runs is still the same one after nobody has looked: where they were, where they are going, and what they are doing.

## Scope
In:
- persons run by rules: their table, its save and its content, with a day for each role
- trips along ways drawn with the course, by the clock, and held up where the ground bars a way, seen or not
- a body that comes out before a client could be told of it, and folds again
- a player told from a person by the slot, in the three places that go by the actor's kind today
- place, facing, kit and hand of a character moved into its person's row
- the desk's window on a person's row, and a day on the demo server

Out:
- goods, money and property (slice 2), reasons to break a plan (slice 4), being spoken to (slice 6)
- spots and ways out of buildings' plans and the map's roads (slice 7); here they are placed by hand
- a character that stays when its player leaves (slice 10), being hurt or killed (slice 12), vehicles (slice 13)
- how a person looks: milestone/own-art

## Context & constraints
- The milestone's DESIGN.md holds the shapes of the tables, and this slice builds the first of them.
- How a tick begins, and how a seat is left and held for its player, is D-G7T6KRHCL4YTRXLC, on main since 2026-12-27.
  The characters' part of this slice builds on it.
- The sim holds ground only within its reach of a player, 16 m in the base content, and tells clients of actors from
  96 m. So most of what a body walks on is held by nobody, and routes, which are built from held ground, end long
  before it does. Far mobs walk there already, by reading the ground a voxel at a time (`server/src/sim/reduced.rs`).
- Taking and placing blocks at will is a playtest tool (D-NVOJ2FN3W5UURZRF). A wall across somebody's way is how a test
  holds them up, and nothing here is balanced around it.
- The change from kind to slot touches the hordes' code. Their lead has agreed to it and sees the diff.
- Nothing is compiled for this milestone until milestone/horde is finished.
- The design had five rounds of review. Its section "Tasks" has seven steps. persons-slots is open, and persons-step can
  be opened beside it, as it needs no world. The others are opened as the ones they name are merged.

## Next

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
