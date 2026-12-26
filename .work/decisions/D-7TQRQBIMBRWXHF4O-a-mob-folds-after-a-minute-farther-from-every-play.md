---
status: accepted
importance: structural
date: 2026-12-26
read_if:
  - you change when a mob folds into a horde, or into which
  - you change one of the distances of the hordes
refs:
  - server/src/sim/herds/fold.rs#step_fold
  - core/src/content/server.rs#ServerHerdsContent
---

# D-7TQRQBIMBRWXHF4O A mob folds after a minute farther from every player than any horde comes out

## Context
D-JVZKFAZKHJMQBQBJ drew the line between bodies and hordes at the edge of the players' interest. A line there would have a zombie fold and come out again as a player walks to and fro over it.

## Decision
A zombie folds once it has been found, at a minute's worth of looks in a row, farther from every player than any horde comes out. It folds into its own horde or a near one of its kind, else into a line of its own, else it stays live.

## Why
- The distance is that of coming out plus that within which a horde takes one in. So a horde that takes one in is never coming out on that tick, and nothing goes round in a circle.
- The minute is for the player who loses the connection or steps back: they find the zombies where they were.
- One that has no horde near stays live and is counted, since moving it to a far one would take it across the land in a tick.

## Consequences
- Whoever changes one of the three distances changes the others with it; content is refused where they would overlap.
- The looks count ticks that ran, not the tick's number, which jumps when the server falls behind.
