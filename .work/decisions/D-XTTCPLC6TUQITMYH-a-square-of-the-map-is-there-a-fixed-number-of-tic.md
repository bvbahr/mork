---
status: accepted
importance: structural
date: 2026-12-24
read_if:
  - you change when the sim may read ground that is still being worked out
  - you change what joins, respawns or far mobs wait for
  - you settle how fast squares of the map are handed out
refs:
  - server/src/residency.rs#keep
  - server/src/residency.rs#take_in
  - server/src/squares/table.rs#settle
---

# D-XTTCPLC6TUQITMYH A square of the map is there a fixed number of ticks after its hand-out, and players' squares go first

## Context
The roads of a square of the layout take far longer to find than a chunk takes to make, and the sim, prediction and the horde's reads of far ground all need them. An answer that comes when a worker happens to be done would let the host's speed into the world.

## Decision
A square follows the chunks' rule (D-EPAZAW7B2F6GAWUE): it is there a fixed number of ticks after it was handed to a worker, and the sim waits if it is late.
- Bodies ask for squares from farther off than they read, and hold a slot from the ask until nobody wants it.
- Squares are handed out at a fixed pace. Who is next is settled at that moment: first what a player wants, the longest wanted in front, and then what only mobs want.
- Who asks for what is settled once a tick, in three passes: first the asks for squares that have a slot, then the asks that ended, then the squares that need a slot.
- A square that is being made keeps its slot until the tick it is due, also when nobody wants it any more.
- Until a square is there its ground is solid and a mob in it stands. Bare land is never shown in its place.

The pace is one square every 2 ticks, there 6 ticks after its hand-out, made by two threads (D-U34ZZSUJOSCJPX7D).

## Why
A replay then holds on any host. Settled at the hand-out, a player who joins where a mob has long waited does not wait with it.

In that order of passes a square that one body leaves as another comes keeps its age, whoever is counted first, and a full table can take a body that changes all its squares at once. A slot given back while its square is still being made would be written by a worker after someone else has it. Given back when the worker is done, it would let the host's speed decide.

## Consequences
- A player's wait for squares is bounded. A mob's is not while players keep asking, and we accept that.
- When a joiner stands on chunks is bounded only if joiners get enough of the chunks sent each tick, which players who move also draw on.
- A request for a seat has a deadline (`join_patience_ms`) that is shorter than some of these waits. So a seat is given before its square is there, or the pace brings the wait under the deadline. A longer patience is the owner's to say.
- A slow host waits and counts an overrun. The levers are the pace and the work of a square, and not a cap on the wait.
- The generator relies on the pace, so the work of a square's list is bounded by caps, and its worst batch is measured on the reference machine (D-U34ZZSUJOSCJPX7D). Placing buildings has no such bound yet for content other than the base game's (B-OYF7E2E7LV7L2ODN): there the sim waits.
