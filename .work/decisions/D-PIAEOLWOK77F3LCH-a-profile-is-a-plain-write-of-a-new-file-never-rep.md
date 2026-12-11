---
status: accepted
date: 2026-12-11
read_if:
  - you change how a profile or another file in the player's folder is written
refs:
  - capi/src/profile.rs#Profiles::write
---

# D-PIAEOLWOK77F3LCH A profile is a plain write of a new file, never replacing one and not synced

## Context
A profile is written inside a frame on the main thread (slice/perf-hud, U-GEEC7FCEUHFLLWEH; D-N7PZZQLOWDUEVKMN), into the player's folder, which also holds the player's keys.

## Decision
A profile is a plain write of a new file that never replaces one, and it is not synced.

## Why
A sync would stall the frame for a data point that needs none of the player's keys' durability; a lost profile is taken again. Never replacing a file means a clash of names cannot overwrite a profile or anything of the player's.

## Consequences
A crash mid-write can leave a profile cut short, and nothing else to clean up: no draft is left behind. A line cut short fails the harness's read.
