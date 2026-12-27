---
status: accepted
importance: structural
date: 2026-12-13
read_if:
  - you change how play time is counted or saved
refs:
  - server/src/characters.rs#capture
  - server/src/characters.rs#let_go
---

# D-WMQCXQKXAUXF4Z5S Live play is projected into each checkpoint and committed to the row only when the seat ends

## Context
A character's play time decides whether it is kept for good (D-U5OHKI2VEOLJ6MUD). Before slice persist a seat's play counted only when it ended, so a checkpoint taken mid-session would have saved none of it.

## Decision
A checkpoint writes each seated character's play as it would stand if the seat ended now, without touching the live row; the live row gains the session's play only when the seat ends, which is when the player leaves. A seat then held for them (D-G7T6KRHCL4YTRXLC) counts no play.

## Why
Crediting elapsed play to the row at a checkpoint without ending the seat counts it a second time when the seat is let go. Rebasing the seat's start at each checkpoint would avoid that, but only for saves that succeed, so a failed write would decide what gameplay counts. Projecting keeps play accounting a matter of seats alone, and a crash still finds the session's play up to the last cut.

## Consequences
Saves and play accounting can change independently; a restart after a crash resumes from the projected play of the last cut.
