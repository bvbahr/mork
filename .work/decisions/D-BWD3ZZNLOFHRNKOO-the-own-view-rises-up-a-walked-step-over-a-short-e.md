---
status: accepted
importance: structural
date: 2026-12-11
read_if:
  - changing how the own view or eye follows steps
  - tuning remote_easing.step_ms
refs:
  - capi/src/remotes.rs#StepLag
  - capi/src/remotes.rs#teleported
  - core/src/content/client.rs#step_ms
---

# D-BWD3ZZNLOFHRNKOO The own view rises up a walked step over a short ease; a teleport ends it

## Context
D-4DJW22T654YXHX4K has the eye and body follow a walked step "over a few frames"; a step drawn at once jolts the view by half a block.

## Decision
The own actor seen from its eyes, and the eye, rise up a walked step over content's remote_easing.step_ms, eased out; a rise higher than a step is a teleport and ends the lag (on faceted ground a counted step can rise up to two voxels, so there only more than that is one: D-MFMGBNQYWUHHQKIB, 2026-12-28); the other actors keep their blend. 200 ms, judged by the owner in play (2026-12-11, open-calls sheet: keep-200).

## Why
An ease-out reads as the body taking the step, not the camera snapping; keeping it in content lets the feel be tuned without code, and a teleport must not drag the view through the world.

## Consequences
The drawn eye lags up to a step below the sim's for step_ms, so aim taken from the sim can differ from the drawn crosshair for that long (B-F72HWL3DLI2HOHJE).
