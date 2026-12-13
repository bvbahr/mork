---
status: accepted
date: 2026-12-13
read_if:
  - you look up, add or replace characters
  - you change the character table's capacity
refs:
  - server/src/characters.rs#locate
  - server/src/characters.rs#restore
---

# D-L57USXSFP6PPXDAT Characters are found through a sorted index derived from the rows, never saved

## Context
While a takeover waits, the sim looks a player's character up every tick; rows change only when a character is created or replaced. D-U5OHKI2VEOLJ6MUD let the index wait for slice persist.

## Decision
Characters are found through a sorted vector of row ids ordered by full fingerprint, sized with the table and counted in its bytes. It is derived: kept through creation and replacement, rebuilt from the rows on load, never saved.

## Why
Lookups outnumber row changes by far, so moving part of the index at a creation buys a bisection on every probe, with no hash growth or tombstones in a frozen block. Saving a second ordering would give the save two truths that could disagree; rebuilding from the rows keeps the rows the only one.

## Consequences
The tests hold the bound: at MAX_CHARACTERS (4096) a probe takes at most 13 comparisons, and churn through repeated saves allocates nothing.
A replacement still scans the table once for the least played row, for strangers only; that scan, not lookup, is what a larger capacity would weigh.
