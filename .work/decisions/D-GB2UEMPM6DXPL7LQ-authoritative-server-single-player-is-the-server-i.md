---
status: accepted
date: 2026-12-04
read_if:
  - you design networking, sessions, single-player or the sim/client boundary
  - you consider lockstep or peer-to-peer
refs:
---

# D-GB2UEMPM6DXPL7LQ Authoritative server; single-player is the server in-process

## Context
Multiplayer from the start is the reason mork exists. Skelly planned lockstep between peers with no
server. That plan drove its "own a deterministic engine" choice, but nothing ever exercised it: one commit
in its whole history mentions lockstep or peers.

## Decision
One authoritative server simulates the world. Clients send tick-stamped inputs and intents and render what
the server replicates. Single-player runs the same server in-process over the same protocol.

## Why
- Lockstep makes every peer simulate every player's surroundings, which scales badly with a living world
  that keeps simulating unloaded regions in the background (skelly's catch-up "block of nine").
- A server makes mods and rules authoritative in one place and resists cheating without extra work.
- A separate single-player code path would diverge. Running the server in-process exercises the network
  boundary in every single-player session, as ahg3's sim-behind-a-session shape already shows.

## Consequences
- The sim never depends on rendering, IO or wall-clock time.
- Every player action is an intent the server admits or refuses, with a reason the UI can show.
- Single-player pays for serialisation (expected to be negligible), and loopback transport can skip it
  later if needed.
