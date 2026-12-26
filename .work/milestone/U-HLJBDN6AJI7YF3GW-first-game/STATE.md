---
phase: initialize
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
- the path to the private content repository (B-6K6IQMTBLIKOY6JC), before any of the game's content is written

Out:
- the game's design and content: they are private (D-GL3QX5ZY5AVEO5GA), and nothing in this repository describes them
- deadvox's survival loop, which comes after

## Context & constraints
- The owner's word of 2026-12-26: a game of its own, made first (D-3POLEMZNRYHNLS6C, amended). `.work/` is public, so units under this milestone speak of mechanisms only.
- It gets a compiling place once milestone/horde is finished. Until then it does what compiles nothing.
- It may begin a step before the owner has played the one before. Not having heard from the owner is never approval, and a step isn't closed until it is played.
- The order of milestone/own-art's work stays as it is. What this milestone can't go on without is brought to the owner by itself.

## Next
Not started. The game's private plan is being held against how other games of its kind fared. The first unit after that is B-6K6IQMTBLIKOY6JC.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
