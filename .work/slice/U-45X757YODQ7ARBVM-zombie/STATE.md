---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - Scenario tests show a lit player seen and chased and a dark one not
  - The zombie's kind and perception values come from content, and the zombie is posed by the composer on every client
  - The owner sees it hunt in play
---

# slice/zombie

## Purpose
Milestone criterion 6 (PLAN slice 12), as the frontier's tracer while night waits on the owner's play: the server simulates one zombie that perceives players by sight and light, from content values, and chases them by steering and collision only (enemies are dumb, D-T5XZ24HUDQ6WR2KP; pathing is horde's).

## Scope
In:
- a zombie kind in shared content that selects sight and hunt mechanisms, with a shared `seen_from_level`;
- perception in core, from the client's own light code (sky, block, carried, cone);
- residency's column tops;
- a server mobs table stepped after players;
- mob spawns from server content;
- the hunt scenario;
- the chase stance on the wire;
- wander and climbing when blocked;
- retiring the direct mob calls from the public header (B-TMKXP2T44GQ4IJ27, unless the lead splits it out);
- the owner's play.

Out:
- contact, attack and damage (survival-loop);
- flow fields, activity tiers and abstract hordes (horde);
- a game spawn rule;
- persisting mobs (11b);
- smarter stalkers (D-T5XZ24HUDQ6WR2KP).

## Context & constraints
- **Already true:**
  - Only seats step, and residency is held around players only (B-AKJYSKDQR6PKSYQO, D-4CXQJOFPTWSCCYRH).
  - `Interest::select` already replicates every actor in the table.
  - `remotes.rs` already spawns a figure for any wire kind.
  - `movement::step` and `MoveInput` already serve a mob's brain.
  - The server has no light today.
- **Must stay true:**
  - per-build determinism (D-276Z5EFVMZJ73CIW);
  - static allocation and zero allocation in steady ticks (D-PSG42SGCEEZ762OS, D-NQZOY45L24TQMRQ7);
  - the 8 ms tick;
  - one sim light model, with the picture never darker than the sim (D-DN5S2O3ILYK6OQWP);
  - the shared threshold (D-IKUFEJPLYD5D3JUI);
  - mechanisms in fixed tables selected by kind (D-JVZKFAZKHJMQBQBJ);
  - the same rules for every actor (D-PEN2IMC2LDAPWBO2);
  - the actor record at its datagram limit (L-LV4XWVD3MPHJB3NI, D-WVI7RZ4E2DOVIKAN);
  - the C API as a contract.
- **Resources:**
  - the pinned bestiary's `shambler` model;
  - task/beam's `Beam::light_at` and its walk;
  - the shared scenario binary and the world scenario;
  - deb19 for the measured run.
- The design is in DESIGN.md and the ordered tasks in PLAN.md.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
The design and plan await the lead's review and the owner's answers (DESIGN.md, Owner questions). PLAN task 1 is next, starting with its content step. Its line-of-sight step waits on task/beam's merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: perception is a pure core function over the client's own light code (an ActorBox flood under residency's tops, carried point lights as flood sources, cone beams through `Beam::light_at`), so that the sim and the picture cannot drift (D-DN5S2O3ILYK6OQWP)
- [ ] decision: a target is seen iff one voxel of its body is within range and field of view, in line of sight, and lit at or above `seen_from_level`; a chunk the sim does not hold counts as opaque
- [ ] decision: `seen_from_level` is one shared level for every viewer, at the top of actors.json, at 5 against the shipped curve (pending owner question 2)
- [ ] decision: a kind selects mechanisms by optional content entries (`sight`, `hunt`); hunt requires sight; their values are tuning
- [ ] decision: mobs are actors stepped by the same `step` from a `MoveInput` their brain writes, after the players and in id order, with their extra state in a server mobs table keyed by actor slot
- [ ] decision: every actor steps only where residency holds around it (D-4CXQJOFPTWSCCYRH widened), so mobs beyond players' reach stall until horde's tiers
- [ ] decision: residency holds its columns' seed tops, built on the generation pool, so the sim never generates to light
- [ ] decision: line of sight and the beam share one voxel walk (`world::sight`)
- [ ] decision: mob spawns are server content (`world.mobs`) until the game has a spawn rule
- [ ] decision: the chase stance rides an idle bit of the last-build kind byte (amends D-WVI7RZ4E2DOVIKAN; task 2)
- [ ] backlog: a game spawn rule for zombies (seeded places, night risers, count per player), from `secret_seed`
- [ ] backlog: a zombie that reaches a player: contact, attack and damage (survival-loop)
- [ ] backlog: a developer spawn tool through the operator desk
- [ ] backlog: cache a box's sky and block flood across ticks until an edit or a load changes it, if the measured tick needs it
- [ ] perf: task 1 measures the sim tick's CPU in the world scenario on deb19 with a hunter among 8 lit players, against the 8 ms tick; task 4 measures the crowd bench's frame time before and after

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 design and plan written, for review
