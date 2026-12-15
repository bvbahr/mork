---
date: 2026-12-15
read_if:
  - changing what the pump, the walk or show writes into the view
  - testing a value the window combines with the own pose
refs:
  - capi/src/state.rs#show
  - capi/src/state.rs#the_eye_rises_up_a_step_without_dropping_back
---

# L-GRIFJAOWNJNE4WLL The camera reads the own pose and its step lag from one view snapshot, so both are written in one place

## Observation
The window reads the view after the walk, as one snapshot, and the camera adds the own step lag to the own pose it finds there. After predict-walk the pump copied the lag into the view and the walk's prediction then wrote a climbed pose without it, so for one frame the eye stood on the higher step with no lag and dropped back once the lag arrived (step-ease-snap). The step ease's tests checked the lag the actors hold, never the lag the camera reads, so none saw it.

## Why it matters
Whatever writes the own pose into the view writes in the same place everything the camera combines with that pose (`show`). A test of a value the client combines with another reads the view as the window does, frame by frame, not the store the value comes from.
