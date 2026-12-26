---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - you add a mechanism a kind can select, or change sight, hunt or wander
  - you change which content changes the structural identity
refs:
  - core/src/content/actors.rs#KindContent
  - core/src/content/actors.rs#WanderContent
  - core/src/content/actors/validate.rs
  - core/src/content/actors/tests.rs#hearing_and_noise_values_are_positive_hearing_requires_hunt_and_only_the_player_makes_noises
  - core/src/content/actors/tests.rs#whether_a_kind_herds_is_structural_and_its_values_are_tuning
---

# D-SAINYWY2CZTTDPCV A kind selects its mechanisms by optional content entries; the selection is structural, their values tuning

## Context
D-JVZKFAZKHJMQBQBJ keeps mechanisms in fixed tables selected by kind, and PILLARS has content hold every value. The zombie brought the first mob mechanisms: sight, hunt and idle wander.

## Decision
A kind selects a mechanism by carrying its optional entry (`sight`, `hunt`, `wander`, and `navigation`, `spacing`, `hearing` and `bash`, which require hunt, and `herd`, which requires wander and not hunt). Hunt requires sight. That a kind can herd is one thing, and that a new world is seeded with hordes of it another, which the server's content says. The player kind selects none of these; its optional `noise` entry is the one source of noises and no other kind may carry it. Which entries a kind carries is structural; their values are tuning. Test hunters omit `wander`.

## Why
Worlds and saves must agree on which kinds see, hunt, roam, herd, route, keep apart, hear and break blocks, so the selection belongs in the structural identity; values only change feel, so retuning them must not invalidate saves. Players are pilot-driven, so a mechanism by which a kind acts on its own would be a second driver: that is what the player does not select. Its `noise` is no such mechanism but what its own steps and builds sound like to the kinds that hear, so it stays optional on the player (a silent player is valid) and is refused anywhere else, where nothing would read it yet it would change a save's identity. Omitting wander from the test hunters keeps the sight-and-light scenarios isolated from roaming.

## Consequences
Every combination that validates can be spawned, stepped and saved. A kind with sight and no hunt takes its looks and acts on none.
