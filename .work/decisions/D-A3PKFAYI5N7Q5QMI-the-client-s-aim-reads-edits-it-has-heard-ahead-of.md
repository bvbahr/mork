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
  - core/src/replica.rs#Replica::block
---

# D-A3PKFAYI5N7Q5QMI The client's aim reads edits it has heard ahead of the chunk's rebuild

## Context
An edit reaches the replica in a frame, but the chunk's mesh is rebuilt later; aiming at the stale mesh targets a block already broken.

## Decision
The aim reads the replica's voxels with heard edits applied, not the meshed chunk.

## Why
A player breaking blocks in a row aims at what the server will judge, not at what is still drawn.

## Consequences
The aim and the server agree on targets while meshes lag.
