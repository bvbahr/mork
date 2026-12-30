---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-26
success_criteria:
  - The owner has played the first version that the game's private plan describes, every step of it
  - Each mechanism the game needs is in the engine under a game-neutral name, with public test content of its own, and CI passes without the private content
  - The first version holds the standing server and client budgets on the reference machine
---

# milestone/first-game

## Purpose
The first game made on mork can be played in a first version, and what the engine lacked for it is there for any game.

## Scope
In:
- the engine's mechanisms that the game's content asks for and doesn't find, each opened as a unit when a line of that content is refused or doesn't do what it should
- the path to the private content repository (task/private-content, U-JD4YURTLBWVCY5CG), before any of the game's content is loaded

Out:
- the game's design and content: they are private (D-GL3QX5ZY5AVEO5GA), and nothing in this repository describes them
- deadvox's survival loop, which comes after

## Context & constraints
- The owner's word of 2026-12-26: a game of its own, made first (D-3POLEMZNRYHNLS6C, amended). `.work/` is public, so units under this milestone speak of mechanisms only.
- It gets a compiling place once milestone/horde is finished. Until then it does what compiles nothing.
- Who builds what, agreed between the leads on 2026-12-27: this milestone's lead builds its slices, persons-slots
  included. The engine's lead keeps the map and its roads with the function that gives a road's course, the new
  ground's movement, and the horde's tick and budget, and reviews every change to shared movement, actors, hearing,
  senses and hordes before it merges. The boundary is settled per slice before it starts.
- It may begin a step before the owner has played the one before. Not having heard from the owner is never approval, and a step isn't closed until it is played.
- The order of milestone/own-art's work stays as it is. What this milestone can't go on without is brought to the owner by itself.
- The owner answered the private plan's second sheet on 2026-12-26. What binds the engine:
  - The first version keeps its full size from the start, and the owner plays it after each of its first three steps.
  - Game time stays as D-ACRGUUGY43XFEXGW has it: nobody pauses, skips or hastens it. A game may set a `game_time_factor` of its own, so no mechanism may lean on one length of day.
    - On a running server, what is in a player's locked room is left alone while they are away, and what they left outside can be taken. That their character stays in the world meanwhile was answered here too, and taken back on 2026-12-28 (below).
- The owner answered seven more questions on 2026-12-26. What binds the engine:
  - A player's character has the needs that persons have. An unmet one weakens and doesn't kill, and what that means is tried in play.
  - What somebody can carry goes by size, for players, persons and load beds alike.
  - Persons also say a short line by themselves when a player is near. The story behind it is told to who asks.
  - The game keeps for a player what they were told, by whom and when, true or not. It marks nothing on a map.
  - A person's body may stay longer than a mob's (D-HQ4LCC5R2F3YULII, amended).
  - The Go program that checks the rules may be built, run by hand only (U-H6ENG7RWTVIE7KFY).
  - Until milestone/horde is finished, slice 2 is designed, and the private content's people are written.
- Both are done. The owner answered four questions on the people on 2026-12-27. What binds the engine:
  - Only whom content names says on purpose what isn't so. Nothing tells a player that it was.
  - Whoever is gone stays gone, and somebody else can take up their work after a while.
  - A few whom content names answer a player's success, each in their own way.
  - The people as written stand. What they need of the engine is in DESIGN.md and in PLAN.md's slices, 17 among them.

- The owner answered on fights and on being away on 2026-12-27. What binds the engine:
  - Who aims hits what they aim at. One hit wounds, and another can put down. Wounds heal by themselves and never kill
    later. Whoever is down can be got up by others for a few minutes, and a further blow kills.
  - A robbery is asked for by a key while aiming. A player who is threatened decides, never the character.
  - A mob that reaches a player holds them if they don't get clear, and several can pin.
  - Needs stand still while a player is away. Strangers can get into a locked room and take nothing. What a holder of
    deposits can't pay is owed for as long as it takes.
  - slice/rules waits for milestone/horde.
  - The owner answered two more on 2026-12-28. What binds the engine:
  - A character is removed at once when its player leaves, always, also out of a fight. "If it turns out it's a problem,
    we'll revisit."
  - Of 40 dead mobs that lie about the oldest goes when another falls, even while a player is near.
- The owner answered on vehicles on 2026-12-30 (milestone/vehicles' STATE.md has all of it). What binds slice 13: the
  first version has no two-wheeled vehicles, which follow as a step of their own after the first car.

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
