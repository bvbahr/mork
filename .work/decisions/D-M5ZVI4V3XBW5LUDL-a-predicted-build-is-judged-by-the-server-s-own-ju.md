---
status: accepted
importance: structural
date: 2026-12-14
read_if:
  - you change how the client aims, predicts or judges a build
  - you consider a server tolerance for reach or sight
  - a predicted build is mispredicted or sent unpredicted
refs:
  - core/src/build.rs#judge
  - core/src/predict/view.rs#judge
  - core/src/predict.rs#Predictor::aim
  - core/src/protocol.rs#told_position
  - core/src/held.rs#applied_at
  - core/src/predict/builds.rs#Cause
---

# D-M5ZVI4V3XBW5LUDL A predicted build is judged by the server's own judge from the pose the server will judge it from, and a denial from a differing pose is the walk's misprediction

## Context
The client shows its own break or place at once, before the server rules on it. The server holds a build to what an honest client can aim (D-6YBFH3WEBI7SLHEA) and judges it from where the player stands when the build applies, not where it was aimed (L-E6KBK27TNMYCECM4). The client sees its own pose exactly through the walk's replay, but sees every other actor only at a pose a few ticks old.

## Decision
The client predicts a build with the server's own judge, from the told pose of the replay state that consumes it, and a reach or sight denial from a pose that differs is a walk misprediction that rolls back, never a server tolerance. Where the client cannot see enough to guess (a stale bystander near the placed voxel, a frame that may omit an actor, an unreadable voxel), the build goes unpredicted, never predicted denied.

## Why
- Judging with the deciding code from the deciding pose leaves two ways for client and server to disagree: the pose, which the walk's rebase already corrects, and the world they judge by, where another player's edit came between (two who place in one voxel both predict it, and one is told `Taken`).
- Judging from the raw, unquantised shown pose (predict-walk's first cut) mispredicts at the edge of reach, because the server never judges from that pose.
- Aiming again at send time would change what the player clicked when the stamp skips a tick.
- A client-claimed pose, or slack on reach, would add a second rule beside D-6YBFH3WEBI7SLHEA and a way to cheat. The client could then no longer predict with the code that decides.
- Judging occupancy against stale remote poses as they are would mispredict in every crowd. Not guessing near another actor costs only that one guess.
- Treating an unreadable voxel as a denial would claim something the server, which holds its own world, would not say.

## Consequences
- A later change to the judge or to `told_position` changes prediction with it. There is no client copy to keep in step.
- The crowded and unready rules are taken at a build's first judgement. A later replay only re-judges the judge's own rules, so a remote walking past, or a chunk briefly behind, does not flip a drawn block.
- Each unpredicted build is counted under its cause, and so is each misprediction under its reason. These counts show how often players feel the gap.
