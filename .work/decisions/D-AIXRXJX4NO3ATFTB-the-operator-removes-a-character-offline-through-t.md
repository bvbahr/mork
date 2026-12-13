---
status: accepted
date: 2026-12-13
read_if:
  - you add an operator command that changes a saved world
  - a full character table declines newcomers
refs:
  - server/src/operator.rs#remove_character
  - server/src/operator.rs#list_characters
---

# D-AIXRXJX4NO3ATFTB The operator removes a character offline through the server binary's own locked load and publication

## Context
A table full of kept characters declines every newcomer (D-U5OHKI2VEOLJ6MUD), and the owner asked for a way out that keeps the rule (owner, sheet 2026-12-07-identity-content).

## Decision
The operator lists characters and removes one by full fingerprint through a subcommand of the server binary, while no server runs. It opens the world through the server's own locked, validated load and publishes through the server's atomic replacement, rewriting everything else as it was.

## Why
A separate tool or a hand edit would need a second reader of the save format, free to drift from the server's, and could rewrite a world a running server owns; the shared lock refuses that (D-HHRH7NGCYLXYZEGC). A full fingerprint, never a prefix, keeps a typo from removing someone else's character. Removal is never automatic: an automatic release would drop the long-played characters D-U5OHKI2VEOLJ6MUD exists to keep, without anyone choosing which (the owner's sheet 2026-12-07-identity-content offered both ways out).

## Consequences
Releasing a kept character is an operator act, never automatic. Further operator commands on a saved world belong in the same subcommand family.
