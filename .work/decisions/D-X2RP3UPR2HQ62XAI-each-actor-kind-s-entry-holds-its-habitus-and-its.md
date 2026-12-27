---
status: accepted
importance: structural
date: 2026-12-08
read_if:
  - you add an actor kind, or a value of how an actor moves, how large it is, or where it sees and reaches from
  - you step, aim or place for an actor, or size the server's tables of kinds
  - you decide whether a value of an actor kind is structural or tunable
refs:
  - core/src/content/actors.rs#KindContent
  - core/src/content/actors/kinds.rs#MorkHabitusTable
  - core/src/content/habitus.rs#MorkHabitus
  - server/src/server.rs#habitus_table
  - server/src/sim.rs#step_player
  - server/src/sim.rs#build
---

# D-X2RP3UPR2HQ62XAI Each actor kind's entry holds its habitus and its model; both are tuning

## Context
Movement, size, eyes and reach were one movement content file that every actor shared, though only players were stepped. Monster kinds differ in all of them, and the server judges each actor's steps, aim and placing by them. The owner chose on the 2026-12-07-identity-content sheet to key them per kind now rather than when monsters step, since pre-pre-alpha owes no save compatibility (D-D6P6OYIFXHKOTV7Z).

## Decision
An actor kind's entry holds its habitus (its size, eyes, reach and movement) and its model, named with the asset pack it comes from, skelly-assets' or mork's own. There is no shared movement file. The server keeps one habitus per kind in a fixed table sized by the most kinds content may declare, and steps, aims and denies placing for each actor by its own kind's. The players' kind is named in content and is one of the kinds. Every value of a habitus and the model are tuning: the full digest covers them, the structural identity does not.
The word is habitus (owner, 2026-12-08): body already names the composer's rig, the skelly.body pack and the first-person own body, so the new meaning takes a word the reader learns from its doc rather than assumes.

## Why
One entry per kind keeps a kind complete in one place (D-KXNRJ3JUHPPXMNEZ), and a kind added by content moves and is drawn with no code change. A fixed table keeps the server's memory frozen at start (D-NQZOY45L24TQMRQ7). Nothing stored depends on a habitus or a model, so as with a block's colour (D-4LRBHAGACUTIZZP6) a retune need not refuse a world. All actors play by the same rules (D-PEN2IMC2LDAPWBO2), so a player's habitus is a kind's like any other.

## Consequences
A client predicts with its player kind's habitus, so client and server must hold the same one, which the handshake's full digest makes sure of. Monster kinds carry habitus values no mechanism reads until they step (B-AKJYSKDQR6PKSYQO).
