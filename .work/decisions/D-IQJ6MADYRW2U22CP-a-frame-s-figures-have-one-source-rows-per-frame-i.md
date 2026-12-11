---
status: accepted
importance: structural
date: 2026-12-11
read_if:
  - you add a timing or a figure the client shows or reports
  - you read the client's per-frame figures from another place
refs:
  - capi/src/timings.rs#FrameRing
  - capi/src/ffi.rs#mork_core_recent_frames
  - capi/src/ffi.rs#mork_core_write_profile
---

# D-IQJ6MADYRW2U22CP A frame's figures have one source: rows per frame in the core beside the timing histograms

## Context
slice/perf-hud (U-GEEC7FCEUHFLLWEH) put the client's timings and heap counts in the debug text, live over a recent window, and in a profile file the owner sends back. The quit and window summaries already read the core's timing histograms (D-NBONQOCRU2UWE2FN).

## Decision
The core keeps a row per frame beside the timing histograms, filled by the calls that fill them, in a ring whose rows are a declared capacity of the process block (D-PSG42SGCEEZ762OS). The debug text's figures, the profile's rows and the summaries all read what those calls left; none of them measures anything of its own.

## Why
Three readers measuring for themselves could disagree about one frame; reading one source, a figure that is wrong is wrong in all three and found once. The core already receives every duration and times some the client never sees (the pump, the workers' jobs), and any client on the C API must state them the same way (D-GFA2WEPZTFD5MWA7). The rows are kept whatever the text shows, as a capture is retrospective: the stutter that made the owner press the key must already be in them.

## Consequences
A new timing is a column of the rows and of the profile, not a new format. Putting the figures in the UI's view model later is a field read from the same call, not a second instrument.
