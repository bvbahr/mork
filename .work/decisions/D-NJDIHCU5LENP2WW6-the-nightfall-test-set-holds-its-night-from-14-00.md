---
status: accepted
date: 2026-12-15
read_if:
  - you change the nightfall test set's day or a night test's phases
refs:
  - content/sets/test-nightfall.content.ts
  - server/tests/night.rs#dark_window
---

# D-NJDIHCU5LENP2WW6 The nightfall test set holds its night from 14:00 to 10:00

## Context
With a single night phase at 14:00, the day interpolates back toward noon as soon as night is reached, so open sky sat below `seen_from_level` 4 for some 9 s of wall time: too short for night hunt phases with joins and walks.

## Decision
The set's overlay authors a second night phase at 10:00 at the night's level, so night holds from 14:00 to 10:00. A night test derives its window from `Day::sky_at` and the threshold, and each phase checks it ended inside the window.

## Why
An authored plateau on the set's own clock needs no new server option and keeps one time control for every night test. Deriving the window rather than trusting a figure makes a slow host fail by name instead of running into dawn.

## Consequences
If the night phases outgrow the plateau on a loaded host, the remedy is a longer plateau in the overlay; the other night tests read neither its length nor its level.
