---
status: accepted
importance: structural
date: 2026-12-23
read_if:
  - you change what the client culls of the actors
  - you add a run of a crowd or change its gates
refs:
  - client/src/actors_cull.c#actors_cull_left_out
  - tools/harness/src/frame_gates.rs#none_left_out
---

# D-PFMVTCYQJRJJWAVB A crowd run fails on any actor left out whose feet are on the picture, and on fewer submitted than its framing stands in front

## Context
The crowd gates counted the actors before the renderer culls, so a cull that dropped zombies it should draw made the frame cheaper and passed. The framing stands some of the crowd behind the eye on purpose, so all of it can never be asked for.

## Decision
Two checks stand together, in the runs judged by the crowd they draw: the three near ones (day, night and lit) and the crowds a server tells. No actor whose feet are on the picture may be missing from what is submitted. The lit run also asks that no actor of the nearest band whose middle a beam lights is missing, wherever its feet are. And a framed run submits at least the share its framing stands in front of the eye past the nearest band. A horde the server tells in that framing (`crowd-d256-told-near`, `crowd-d256-told-night-near-lit`) submits that share at each farther level by itself, as nothing scripts where its zombies walk to. The nearest band has no least number submitted, framed or told: a walk can carry its zombies out of view, and only the first check speaks for them. A told crowd without a framing (`crowd-d128-told`) has the first check alone, since nothing says how many its picture holds.

## Why
The first finds a wrong cull and passes a camera that shows no horde; the second finds that camera and is too low to find a few left out. The count reads the matrix the actors are drawn with and their feet, and neither the planes nor the boxes the cull judges by, so a fault there cannot hide itself. The far crowds (`crowd`, `crowd-d128`, `crowd-d256` and their nights) are baselines for cost: their client prints the count too, and no gate reads it, so such a run that passes says nothing of what was culled.

## Consequences
The check takes it that only what is off the picture may be culled. A cull of hidden actors, behind a wall or a hill, would fail it rightly drawn, and has to change this count with it. A body with its feet off the picture and its head on it is not counted, unless it is one the lit check asks for.
