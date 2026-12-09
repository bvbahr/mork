---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you key characters, saves or permissions to a player
  - you touch TLS, certificates or connection trust
  - you change what happens when a player joins while a session of theirs plays
  - you change the trust screens, the known servers or forgetting a server
refs:
  - core/src/net/trust.rs#Fingerprint
  - core/src/net/trust.rs#Pins
  - core/src/net/client.rs#session
  - server/src/characters.rs
  - server/src/sim.rs#admit
  - client/src/platform.c#player_folder
---

# D-PGXHPDFUMPM7NPDX The player's key is a client keypair; servers are trusted on first use

## Context
Characters in a save must be keyed by something, and QUIC requires TLS, so self-hosted servers need a certificate story. No accounts or services are in scope. Slice identity built it, and the owner settled what it left open (2026-12-07).

## Decision
- A player is known by a client-generated keypair, the player's key: one key for every server, kept with the known servers in the player's folder (owner, 2026-12-07).
- A player is its key's fingerprint, taken from the TLS handshake in which each side proves the key it shows; a server keys characters by it.
- When a player joins while an earlier session of theirs plays, the earlier session is ended and the newest takes the character over (owner, 2026-12-07).
- A client trusts a server's key on first use and pins it to the address. While the player is asked, no connection is held: a key trusted is pinned and the join begins again.
- A changed server key is refused, never accepted from that screen. The known servers screen reached from it can forget the server, with no further confirmation, and the next join asks the player afresh (owner, 2026-12-07).

## Why
- It needs no service and no accounts, and it is familiar from ssh.
- A fingerprint from the handshake is one the server has seen proven, never a claim.
- The player may take as long as they like to answer, so a held connection would be a server's resource spent on a question.
- The one who joins last is the one at the keyboard; a session left on a dead link must not lock its player out.
- A one-click accept of a changed key teaches the click through the warning the pin exists for: the forget screen is the deliberate step, and the trust question after it the safeguard.

## Consequences
- A lost key is a lost character; there is no recovery (owner, 2026-12-07).
- One key for every server lets servers correlate a player, and a client shows its key to every server it reaches before it judges the server's pin, so a player is known to a server they then refuse (owner, 2026-12-07: accepted).
- Scripted clients each need a key of their own, or they take each other's sessions over.
