---
created: 2026-12-28
---

# B-L2PHOOSIO5SQLYKP A pack doesn't use a doorway whose sill is a block high

## Why
A doorway whose sill is one block high is refused by the hordes: the search for a door judges it at the height the hunters stand on and takes no block's step into it (`server/src/spacing/door.rs`). They pick another door, or strike the wall. The ground of blocks and the new ground do the same, so it isn't a fault of either, but a player who lays one row of blocks in a door keeps a pack from using it.

## Done-when
- A pack goes in through a doorway with a sill of one block, or the owner has said that it need not

## Notes
TODO
