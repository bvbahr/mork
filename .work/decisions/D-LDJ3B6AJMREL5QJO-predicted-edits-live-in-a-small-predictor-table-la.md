---
status: accepted
importance: structural
date: 2026-12-14
read_if:
  - you change where predicted builds are kept or how replay collision, the judge or aim read terrain
  - you consider writing a guess into the replica
  - a chain of predicted builds fails to unwind
refs:
  - core/src/predict/builds.rs#Builds
  - core/src/predict/builds.rs#Builds::written
  - core/src/predict/view.rs#Overlaid
  - core/src/content/client.rs#MAX_PREDICTED_BUILDS
---

# D-LDJ3B6AJMREL5QJO Predicted edits live in a small predictor table laid over the replay's collision and re-judged in every replay, never in the replica

## Context
A guessed build has to be felt at once: the walk's replay collides with it, the judge reads it, and so does the aim. Yet the replica is the server's word (D-X64KZJS6PXJEYSZI). Guesses also come in chains, such as a place resting on an earlier place, and a chain must unwind when its first link is denied.

## Decision
Each sent build keeps an entry in a fixed predictor table beside the replay ring until it is resolved. Replay collision, the judge and aim lay the same entries, those that apply at that step, over the replica. Of the replica, the aim reads the edits heard (D-A3PKFAYI5N7Q5QMI), while replay collision and the judge read a current chunk with the edits of its runs. A pending entry is judged afresh in every replay at the step that consumes it.

## Why
- Writing guesses into the replica and undoing them later would stop the replica being the server's word. Undoing would also need a log of overwritten voxels interleaved with the edits that arrive.
- One overlay with no per-step order, where every guess applies from the base, would judge a place against a world it was not built in, so chains would not unwind. Re-judging each pending entry at its own step makes a later build come out denied by itself once the one it rested on goes, exactly as the server will judge it.
- The table is small and grouped by chunk because replay collision asks the view many times a step. A table as long as the replay ring would be scanned at every voxel query.

## Consequences
- The replica never needs an undo. Every entry eventually leaves, through its outcome, through the replica reaching the version it landed at, or with its chunk, so correctness never rests on an outcome arriving.
- A landed entry is laid over the replica only until the replica's contiguous heard version covers it or a newer edit of its voxel is heard, so it never masks a later edit already heard. The second is needed because the contiguous version stops at a gap, and it cannot replace the first, which also ends a build whose chunk has arrived.
- An entry older than one that has landed at its voxel writes nothing more, also after the newer has left: the server takes builds in the order they were sent, and the older one's outcome may be lost.
- A build sent while the table is full goes untracked and is counted. The table's size is content (`world.predicted_builds`) under a ceiling set in code.
