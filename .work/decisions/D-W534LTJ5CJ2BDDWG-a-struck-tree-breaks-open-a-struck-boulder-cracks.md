---
status: accepted
date: 2026-12-27
read_if:
  - you draw damage on trees and rocks, or mark what a player aims at
refs:
---

# D-W534LTJ5CJ2BDDWG A struck tree breaks open, a struck boulder cracks, and the aim mark is a pale line only

## Context
The grey patch that grew with the damage didn't look good to the owner. Pictures of the real client compared four ways (`gpc21:/opt/coding/share/mork/damage-marks/`, trial/damage-marks at 0fa38c1ad, never merged).

## Decision
The owner, 2026-12-27:
- A struck tree's shape breaks: a bite with splinters, in three stages, on the side of the blows. The bite is shallower than in the pictures, so that it never looks like a gap one can shoot through.
- A struck boulder keeps its shape and gets cracks.
- A tree or boulder aimed at gets a thin pale line round it. It is neither greyed nor made brighter.

## Why
The tree's bite reads from 8 m off. A boulder stops shots with its full shape until it goes, and cracks don't hide that. The owner gave no reason for the line; it keeps the plant's colours.

## Consequences
- The server tells everyone the stage and the side of the blows, late joiners too, and the client cuts the tree's shape.
- The struck shapes are made at build time and the client only picks one. The server tells stage and side, and saves neither.
- Timed on the reference machine (2026-12-27): 64 struck trees in full shape cost 0.6 ms of GPU time at p99 over the same wood unhurt, by day and by night; a blow costs no frame anything.
- The owner on it as built, 2026-12-30: "yes, the marks are okay".
