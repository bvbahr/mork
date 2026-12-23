---
status: accepted
importance: structural
date: 2026-12-07
read_if:
  - you change what the client's aim or build preview reads
refs:
  - client/src/dig.c
  - capi/src/state.rs#CoreApi::aim
  - core/src/predict/view.rs#Overlaid
  - core/src/replica.rs#Replica::voxel
---

# D-A3PKFAYI5N7Q5QMI The client's aim reads edits it has heard ahead of the chunk's rebuild

## Context
An edit reaches the replica in a frame, but the chunk's mesh is rebuilt later; aiming at the stale mesh targets a block already broken.

## Decision
The aim reads the replica's voxels with heard edits applied and the player's own writing predicted builds laid over them (`Overlaid::voxel`), not the meshed chunk, cast from `told_position` of the shown horizon (or `server_pose` while fenced or unshown).

## Why
A player breaking or placing blocks in a row aims at what the server will judge — including heard edits and the player's own in-flight predicted builds — not at what is still drawn.

## Consequences
The aim and the server agree on targets while meshes and round trips lag; a landed predicted build stays overlaid until the replica's contiguous heard version covers its landed version or a newer edit of its voxel is heard, past a gap too. One that arrives after a newer edit of its chunk, or that the queue lets go unbuilt, is read too, from a small pool of its own. Once the aim goes without one, for want of room or for a block the palette lacks, it reads none of that chunk's from that pool until a chunk at or past the newest it went without is held, and has only what the runs give it.
