---
status: accepted
importance: structural
date: 2026-12-22
read_if:
  - you add state to a voxel, or change how a chunk is stored, sent, saved or hashed
  - you copy or compare voxels by block alone
refs:
  - core/src/world/voxel.rs#Voxel
  - core/src/world/chunk.rs
  - core/src/world/codec.rs
---

# D-WAOXUGTAMGD2HA2M A voxel is one 16-bit word of block and ramp mode in every copy, on the wire and in the save

## Context
A ramp mode is per voxel and can be set by a player anywhere. One cellar in a chunk passes 256 changed voxels and a dug-out chunk about 4000, so any bounded table of marks is met in ordinary play.

## Decision
Block and mode share one 16-bit word, `Voxel`, checked when it is made from bits. Every copy holds the word: the sim's chunk, a client's slot, the edit, the wire and the save. A read that wants the block alone says so.

## Why
A second array beside the blocks is one more thing each copy, hash, message and rollback can forget, and forgetting it shows only as a lost mark much later. A table per chunk needs an answer to overflow, and every answer loses a player's mark or an edit. The palette and the modes fit the sixteen bits a voxel of a chunk took already, so a chunk without marks keeps its hash, its bytes on the wire and its bytes in the save.

## Consequences
- A client's slot can no longer hold a voxel in one byte, so its chunks take twice the memory. If memory is short, block and mode fit twelve bits.
- Digging and placing mark a voxel off, so placing a block where it already stands is an edit, unless that voxel is marked off already.
- Older saves and older builds are refused.
