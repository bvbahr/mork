---
date: 2026-12-11
read_if:
  - you set a scripted player's pitch for a run that builds
  - you shoot the own body from the eyes while it builds
refs:
  - client/src/dig.c#SCRIPTED_PITCH_TURNS
  - tools/harness/src/run/frame_run.rs#FRAME_BUILD
---

# L-UAXDMTRPDSF3CJYD A scripted builder looking down steeper than the scripted pitch may stop building once it has dug through

## Observation
A scripted builder that looks down steeper than the client's scripted pitch may stop building once it has dug through: at -0.2 turns it built once in each of 3 runs, at -0.18 it built 42, 1 and 42 times, and at the scripted -0.1 it built all visit in every run. That the steeper aim goes down the hole past the player's reach is inferred, not shown.

## Why it matters
A run that wants its builder to keep building, or a shot that wants the feet in view as well as the striking arm, cannot get both by steepening the pitch, and a scripted player's builds are not shown by its own log, so a pitch that stops them goes unnoticed.
