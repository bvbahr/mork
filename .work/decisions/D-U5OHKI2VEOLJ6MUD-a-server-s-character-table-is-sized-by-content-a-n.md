---
status: accepted
importance: structural
date: 2026-12-08
read_if:
  - you change how many characters a server keeps, or which one a newcomer replaces
  - you change when a character is kept for good
refs:
  - server/src/characters.rs#replaceable
  - core/src/content/server.rs#ServerPlayersContent
  - core/src/content/server.rs#MAX_CHARACTERS
  - content/local/server.ts
---

# D-U5OHKI2VEOLJ6MUD A server's character table is sized by content; a newcomer at a full table replaces the least played character not yet kept

## Context
A server keeps a character for each player who joined it (D-PGXHPDFUMPM7NPDX), in a table that is part of the server's block and cannot grow (D-NQZOY45L24TQMRQ7). Keys cost nothing to make: the security review of slice identity filled the table with 256 throwaway keys in 8.6 s and locked every new player out.

## Decision
- The table's capacity is content, within a mechanism limit (MAX_CHARACTERS); it stays 256 for LAN play until slice 11b revisits it (slice persist, which kept it) (owner, 2026-12-07).
- A character played as long as content's keep threshold, or longer, is kept for good. A player new to a full table takes the place of the least played character that nobody has and that is not yet kept, and is declined when there is none. A character is had by the seat that plays it, or by its player while a seat is held for them (D-G7T6KRHCL4YTRXLC). The owner kept this rule (owner, sheet 2026-12-07-identity-content).

## Why
Capacity is a value an operator may want different, so it is content. Replacing only characters that were barely played turns a flood of fresh keys from seconds into hours of play on every seat, and the least played go first so the players who stayed longest keep theirs. At 256 the table is searched whole at a join for nothing worth measuring, so an index waits (since D-L57USXSFP6PPXDAT).

## Consequences
- A table full of kept characters declines every new player until an offline operator removes one by its full fingerprint (D-AIXRXJX4NO3ATFTB). Slice persist kept the capacity at 256 for LAN play.
- Lookups go through a sorted index (D-L57USXSFP6PPXDAT).
- An operator allowlist is the longer-term bound on who may make a character (B-5WCZVCAMZCNGNNJI).
