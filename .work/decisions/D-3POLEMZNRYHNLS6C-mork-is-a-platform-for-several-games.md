---
status: accepted
importance: cornerstone
date: 2026-12-09
read_if:
  - you add an engine mechanism or name one
  - you scope milestone/moddable or a mod surface
  - you put a game rule in code rather than content
refs:
  - PILLARS.md
  - content
  - core/src/content
---

# D-3POLEMZNRYHNLS6C mork is a platform for several games: one of its own is made first, deadvox after it

## Context
Owner, 2026-12-09: the ambition is for mork to be the engine and platform on which deadvox runs, and on which a second, different game can run as well: a 3D terrarioid built on vertical traversal (a grappling hook that swings off any block) and subterranean biomes worth exploring. The terrarioid is a riff, not scheduled work.

Amended 2026-12-26 (the owner, on a review sheet: a game of its own, made first): deadvox was the first product until then. A new game, whose design and content are private (D-GL3QX5ZY5AVEO5GA), is now made before it, as milestone/first-game. deadvox stays as it is, and its survival loop follows.

## Decision
mork is a platform for more than one game. Typed moddability (PILLARS.md) is not only how players change deadvox; it is how a whole second game is made. A game is content plus mods on the engine's mechanisms, never a fork of the engine.

## Why
Two games pull the engine in different directions, which keeps it honest: a mechanism that fits only deadvox's loop shows up as one a second game cannot use. It is also the strongest test of the moddability pillar: if a rope that swings a player can come as content plus one general physics mechanism, the engine is doing its job; if it needs deadvox's code changed, the boundary is in the wrong place.

## Consequences
- A game-specific rule (zombies, scavenging, darkness as deadvox uses it) lives in content and mods, behind general mechanisms the engine names in its own words, not deadvox's.
- A new mechanism is asked "would a second game use this, or only this one?"; one that only one game would use is content or a mod surface, not engine code.
- milestone/moddable is judged against both games: its exit includes showing that a mechanism the terrarioid needs (a rope constraint, per-block anchor properties) could be added without touching deadvox's content.
- Names in the engine, the C API and the core stay game-neutral; a game's words belong to its content.
