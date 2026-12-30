---
status: accepted
importance: structural
date: 2026-12-27
read_if:
  - you raise a cap of the map's generator or add work to making a square
  - you change how many threads the server starts, or the pace at which squares are handed out
refs:
  - server/src/squares/table.rs#MAKERS
  - server/src/squares.rs#start
  - core/src/world/map/worst_batch.rs
  - server/tests/world/map_squares_whole.rs
---

# D-U34ZZSUJOSCJPX7D Two threads make the map's squares, since one doesn't fit the worst square

## Context
A square of the map has to be there a fixed number of ticks after its hand-out (D-XTTCPLC6TUQITMYH), so the worst square a map can ask for has to be made in the time its thread has. One is handed out every 2 ticks and is there after 6. The plan was one thread, with a second in reserve, and a cheaper reading of the ground under lone buildings if that wasn't enough.

## Decision
Two threads make squares and nothing else, whatever `generation_threads` says. Whichever is free takes the next one up. The cheaper reading is not built.

## Why
- On the reference machine the worst batch, driven to the generator's own caps beside a busy chunk thread, takes 99.00 ms at its slowest with one thread, which has 66.67 for a square. With two it takes 94.21 of 133.33, and no chunk is late.
- Ten kinds of work in the batch fall short of their caps. Scaled up they are reckoned, not measured, to bring it to about 121 ms, which still fits.
- The cheaper reading alone would not have brought one thread under its limit, and it changes how the ground under lone buildings is read, which every client's prediction shares.
- The real maps are far below the caps: the dearest of 32 searched squares takes 16.04 ms at its slowest. The second thread is there for the promise, and mostly sleeps.

These figures are of a square's list: its places, links and roads. They are not of a finished square, which has its border work and its buildings placed as well. Of those only the base game's are measured, with everything in them: its 20 dearest squares take 10.1 ms at most. What another content pack's buildings may ask for has no bound: two worst cases made for it took 494 and 585 ms (B-OYF7E2E7LV7L2ODN).

## Consequences
- The world doesn't depend on which thread makes a square or on which is done first.
- A second maker's room is taken at the start.
- Whatever raises a cap of the generator, or adds work to a square's list, runs `map_squares::worst_batch` on the reference machine again: some 12 ms are left by the reckoning.
- Whatever adds work to a square's border or to placing its buildings runs `map_squares::whole::whole_square` there: `worst_batch` does not see it.
