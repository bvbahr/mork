---
status: accepted
importance: structural
date: 2026-12-28
read_if:
  - you change which places are joined, how far a road may leave its line, or how much tunnel it may try
  - you want to make squares of the map cheaper, or keep roads between them
refs:
  - core/src/world/map/links.rs#octagon
  - core/src/world/map/links.rs#order
  - core/src/world/map/mod.rs#MAX_NEAR_LINKS
  - core/src/world/map/mod.rs#MAX_BORES
  - core/src/world/map/tunnel.rs#TRIED
---

# D-FYDN4WUOT3WVKDJ5 A square of the map finds its links by an octagon round each, and fixed limits hold its work, with no shared store and no cap on the whole

## Context
Each square of the map is worked out from the seed and its place alone, and the roads that cross its border belong to its neighbours too. It has to be made within the pace (D-XTTCPLC6TUQITMYH), so the worst square on paper needs a bound, and two squares that share a road must agree on every part of it.

## Decision
- A square works out only the links whose road can touch it. An octagon round the straight line between a link's two places holds whatever way its road takes, and says which those are.
- Which places are joined goes by an order in which no two links are equal, and in which no chain of ever earlier links goes on without end: by length, then by the squares' distance from the middle of the world.
- A square has at most 12 such links. A road may try 300 m of tunnel in all, and have two bores.
- No road is kept in a store that squares share, and no square has a cap on its work as a whole.

The owner, 2026-12-26 (sheet new-looks), said yes to the 300 m and the two bores.

## Why
- An octagon follows from the two places alone. So every square finds the same links, before any road is known.
- With ties broken by plain numbers, a place could be left apart: each link can be ruled out by an earlier one, and on a map without an edge such a chain need not end.
- Each limit is one that every square works out alike. A cap on a square's whole work isn't: one square would give up on a road that its neighbour still makes, and the road would end at the border.
- A shared store does nothing for the square that is asked for first, and the bound has to hold for that one.
- The limits on tunnels take much of the dearest work away, and hardly a main road with it.

## Consequences
- The 12 is proven, and not measured. It rests on three rules that keep links apart, which its test names. Whoever changes one proves the number again: without one of them it is 16 to 36.
- A road on a border is worked out by each square it touches. That is paid each time.
- Whatever raises one of these limits runs the worst batch again (D-U34ZZSUJOSCJPX7D).
