---
status: accepted
date: 2026-12-29
read_if:
  - you change how two grounds meet, or the width of the patches at a border
refs:
---

# D-7CIV36DLWE3EOPA4 Rock and grass reach into each other in patches of medium width

## Context
Where rock met grass the ground changed in a hard line (D-NUPQAH6Q7KKYPVIN asked for a softer one, with pictures first). Patches of each in the other were built with their reach as one number of content, `fray`, and shown at 3, 6 and 12 on the sheet rock-border (`gpc21:/opt/coding/share/mork/rock-border/`).

## Decision
The owner, 2026-12-29: `medium`, so `fray` is 6 in the base game's site-generation pack. Half of the ground that changes lies within 21 m of the old line and 90 % within 79 m.

## Why
It was the width recommended: the straight line is gone, and it stays clear where the rock country begins. Narrow is a wavy line with hardly any patches; a big patch of the wide one can look like a meadow of its own in the rock.

## Consequences
- WORLDGEN_VERSION is 9.
- A border chunk costs about 6 us more at p99; well inside a country nothing changes.
- The game that builds on this content can choose another width; 0 is the hard line.
