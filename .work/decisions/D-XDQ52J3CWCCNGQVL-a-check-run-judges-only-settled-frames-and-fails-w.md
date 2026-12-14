---
status: accepted
importance: structural
date: 2026-12-11
read_if:
  - you add or change a check run or its viewpoints
  - a check run fails as unsettled or for too few pixels
refs:
  - client/src/window_main.c#check_failure
  - client/src/window_main.c#CHECK_MOST_SKIPPED_PERCENT
  - core/src/replica.rs#settled
  - tools/harness/src/frames.rs#check_light
---

# D-XDQ52J3CWCCNGQVL A check run judges only settled frames and fails when it proves too little

## Context
The check's oracle is computed afresh from the replica, so it must judge a frame drawn from the state the replica holds. A frame drawn while meshes, light grids or carriers are still on their way would read darker than a sim that has moved on, and a check that judged little or nothing would pass by default.

## Decision
- A check run holds the camera at each viewpoint until a settled frame is judged, up to content's `camera.check_settle_frames`, and shoots that frame.
- A viewpoint never judged, or left unjudged because a carried light's box was not all held, a frame judging no pixel, one skipping over a tenth of its pixels or reaching outside what is held, fails the run; so does a set judging none of the lit, carried or actor pixels it is made to show.

## Why
- Judging only settled frames makes a failure mean darker, never late: an edit or a carrier's step between drawing and readback leaves the frame unjudged instead of failing or passing it.
- A run is evidence only of what it judged: failing on too little proof keeps a camera pointed at the sky, or a set whose glowstick never lit anything, from passing as a check.

## Consequences
- Check runs take standing viewpoints with idle players; what moves is held to the sim by the CPU tests.
- Content tunes the settle wait; a set that cannot settle within it fails as such.
- A frame drawn from a predicted build's shown slot is unsettled, since it is not the replica's state (D-FJ7Q2TFMHGGSNBPI).
