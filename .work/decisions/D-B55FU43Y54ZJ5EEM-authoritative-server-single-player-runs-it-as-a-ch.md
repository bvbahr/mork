---
status: accepted
importance: cornerstone
date: 2026-12-04
read_if:
  - you work on single-player, or on how the client starts or reaches a server
  - you put state, a thread or an allocator in the process that both client and server could share
refs:
supersedes:
  - D-GB2UEMPM6DXPL7LQ
---

# D-B55FU43Y54ZJ5EEM Authoritative server; single-player runs it as a child process on loopback

## Context
Multiplayer from the start is the reason mork exists. Skelly planned lockstep between peers with no server and never exercised it. D-GB2UEMPM6DXPL7LQ made single-player the server in-process, which the whole-picture review found would need process-global state undone, an allocator split and a thread budget shared with the client.

## Decision
One authoritative server simulates the world. Clients send tick-stamped inputs and intents and render what the server replicates. Single-player starts the same server binary as a child process and connects to it on loopback over the same protocol (owner, 2026-12-04). It is built in survival-loop, not shared-world.

## Why
- Lockstep makes every peer simulate every player's surroundings, which scales badly with a living world.
- A server makes mods and rules authoritative in one place and resists cheating without extra work.
- A child process takes the same protocol path as multiplayer, keeps a server crash from taking the client with it, and keeps the client's frozen-allocation check and the server's block apart with no split. Its costs are process handling on Windows and a second process's memory.

## Consequences
- The sim never depends on rendering, IO or wall-clock time beyond its tick.
- Every player action is an intent the server admits or refuses, with a reason the UI can show.
- The client and server never share a process, so neither needs to undo process-global state for the other.
- Single-player's memory on the reference machine is the client's budget plus the server block, measured when survival-loop builds it.
