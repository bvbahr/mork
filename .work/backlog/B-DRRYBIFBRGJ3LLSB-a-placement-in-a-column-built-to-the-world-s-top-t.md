---
created: 2026-12-28
---

# B-DRRYBIFBRGJ3LLSB A placement in a column built to the world's top takes a whole tick of the new ground's sim

## Why
On the new ground, a player who comes back into a column built solid to the world's top is searched a place over the whole height, and nearly every chunk of that height is made for it: 258 chunks, about 16 ms on the sim's thread (release build, gpc21 under load, 2026-12-28; 2-6 chunks and well under 0.1 ms where the place is clear or a single block stands in it). A tick at 60 Hz has 16.7 ms for everything. It takes a build of that height just where somebody left, so it is rare, but players can bring it about on purpose. Main's ground was not measured for this. Found while building task/placing-room; as dear before it.

## Done-when
- the longest a placement can hold the sim's tick is measured on the reference machine for a column built to the world's top, and either it stays within a limit written down beforehand or the search is split over ticks or cut short

## Notes
TODO
