---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-11
awaiting: owner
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
- perception in core, from the client's own light code (sky, block, carried; cone in code and module tests only);
- residency's column tops, and one availability policy for perception's inputs;
- a server mobs table stepped after players, with a bounded per-tick light table;
- mob spawns from server content (a keyed map) and from the operator desk;
- hunt phases in `night.rs`'s glowstick test, with the nightfall set's night held, and the shared world's measured hunt phase;
- the chase stance on the wire;
- wander and climbing when blocked;
- retiring the direct mob calls from the public header (B-TMKXP2T44GQ4IJ27, unless the lead splits it out);
- the owner's play.

Out:
- contact, attack and damage (survival-loop);
- flow fields, activity tiers and abstract hordes (horde);
- a game spawn rule (backlog);
- playable cone hunting and a flashlight in content (gated on task/beam's actor lighting and never-darker work, and its owner gate);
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
  - task/beam's `Beam::light_at` and its walk (merged; beam is held only for the owner's call);
  - the shared world scenario, and the nightfall set's clock;
  - the reference machine for the measured run, through a bare `mise run deploy U-45X757YODQ7ARBVM scenario-world`.
- The design is in DESIGN.md and the ordered tasks in PLAN.md.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
awaiting the owner's sheet drive-calls/2026-12-11-zombie/2026-12-11-zombie.ask.json (shelf), questions 1–4 block task 1's coding
- The sheet's ids map to DESIGN's questions: seen-level (1), zombie-values (2), no-ground (3), at-reach (4), demo-zombies (5), chase-stance (6).
- Question 5 is needed before task 1's demo step completes it, and question 6 before task 2.
- The design has been revised after its review and two verify passes.
- Then PLAN task 1, starting with its content step.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Design reviewed in five rounds by the review model (verdicts in the session scratchpad, U-45X757YODQ7ARBVM-verify{,2..5}.md); the close-out check: ready to code task 1 once the owner answers questions 1-4

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: perception is a pure core function over the client's own light code (an ActorBox flood under residency's tops, carried point lights as sources of one flood, cone beams through `Beam::light_at`), so that the sim and the picture cannot drift (D-DN5S2O3ILYK6OQWP); cone perception is played only once beam's actor lighting and never-darker work land
- [ ] decision: a target is seen iff one voxel of its body is within range and field of view, in line of sight, and lit at or above `seen_from_level`
- [ ] decision: what the sim does not hold it neither sees through nor lights: a target whose box chunk or column tops are not held is unseen for the tick and counted, never guessed as open sky or generated on the tick; chunks beyond the world's vertical span are laid from tops as the client lays them
- [ ] decision: `seen_from_level` is one shared level for every viewer, at the top of actors.json, chosen against the shipped curve (owner question 1)
- [ ] decision: a kind selects mechanisms by optional content entries (`sight`, `hunt`); hunt requires sight; their values are tuning
- [ ] decision: mobs are actors stepped by the same `step` from a `MoveInput` their brain writes, after the players and in id order, with their extra state in a server mobs table keyed by actor slot
- [ ] decision: each target's light is computed at most once a tick into a bounded table of lit-voxel bits keyed by actor slot, with tick and incarnation, from one perception scratch made at start
- [ ] decision: every actor steps only where residency holds around it (D-4CXQJOFPTWSCCYRH widened), so mobs beyond players' reach stall until horde's tiers (owner question 3)
- [ ] decision: residency holds its columns' seed tops, built on the generation pool with the column's load and published under residency's deterministic contract, so perception adds no generation on the tick
- [ ] decision: line of sight is the beam's `Walk` through a narrow public query beside it; `OpacityBox::walk` keeps using `Walk` directly
- [ ] decision: one `Sim::spawn_mob`, called from server content's keyed `world.mobs` (sorted-key order) and from the operator desk; the desk's spawn and removal keep its queue contract and cap, return typed errors, remove only a mob of matching id and incarnation, and mobs hold at most `capacity.actors` less `capacity.players`
- [ ] decision: `perception_lights` (successful evaluations) is published with `hunt_ticks` (every completed tick with a mob in the table) as one wrapping 32+32-bit atomic word, so a phase with a positive minimum of ticks can prove every tick lit every eligible player; unavailable attempts are counted apart
- [ ] decision: the desk's perception read copies, under the desk's queue and cap, the verdict a mob actually reached for a target at the last completed tick, from a preallocated viewer-by-target table stamped with tick and both incarnations; any actor, a player above all, is a valid target, and a stale handle reads as no such mob or target; the read adds no lock beyond the desk's existing `try_lock`. It is the authority tests judge lit and dark on, since a client's figure light lacks chunks and trails its relighting
- [ ] decision: the desk's mob requests are measured as named stress shapes (24 failed searches over a search fixture whose tally a module test verifies, a 12-12 search-edit mix, fresh-chunk edits), not as a bound on every admissible tick; successful placement at the window's end, state-dependent edits and the tick's other work are stated as not covered
- [ ] decision: a voxel edit a test waits on is fenced by the desk edit's reply and then a perception read's completed tick, since no actors frame carries an edit
- [ ] decision: the nightfall test set holds its night from 14:00 to 10:00 with a second night phase, so night tests have a window derived from `Day::sky_at` and the threshold
- [ ] decision: the chase stance rides an idle bit of the last-build kind byte (amends D-WVI7RZ4E2DOVIKAN; task 2)
- [ ] backlog: a game spawn rule for zombies (seeded places, night risers, count per player), from `secret_seed`
- [ ] backlog: a zombie that reaches a player: contact, attack and damage (survival-loop)
- [ ] backlog: a developer spawn tool on the operator desk's `spawn_mob`
- [ ] backlog: cache a box's sky and block flood across ticks until an edit or a load changes it, if the measured tick needs it
- [ ] backlog: a shared voxel walk with the opacity box's coarse skip for both the beam and perception, if perception's line of sight shows in the measured tick
- [ ] perf: task 1 measures the tick with perception lighting all eight players on every tick (the shared world's `hunt` phase against its eight-player `stand8` baseline, and the desk's stress shapes over the search fixture: 24 failed spawns and a 12-12 search-edit mix, beside 24 fresh-chunk edits) through a bare `mise run deploy U-45X757YODQ7ARBVM scenario-world` on the reference machine, against the standing 8 ms budget; task 4 measures the crowd bench's frame time before and after the same way

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 design and plan written, for review
- 2026-12-11 design revised after review (5 Must, 4 Should, 1 Nit)
- 2026-12-11 design revised after the verify pass (N1 to N5, findings 3 and 8, owner questions)
- 2026-12-11 design revised after the re-verify (R1 to R4); awaiting the owner's sheet drive-calls/2026-12-11-zombie
- 2026-12-11 design revised after the third verify (F1 to F4)
- 2026-12-11 design revised after the fourth verify: desk shapes measured as stress shapes, player targets valid, lock wording
