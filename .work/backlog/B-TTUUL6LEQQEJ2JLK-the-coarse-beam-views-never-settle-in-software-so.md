---
created: 2026-12-29
---

# B-TTUUL6LEQQEJ2JLK The coarse beam views never settle in software, so the light check cannot judge them there

## Why
`glow-beam-coarse` and `glow-beam-own-coarse` never get judged in software on gpc21: the client draws, takes its shots and
leaves cleanly, but both viewpoints "never settled in 120 frames", and the run exits 1. It is not the beam's walk: each
failed so in 6 of 6 rounds at `3cd2bdc4c` and in 6 of 6 at its parent `8833a6990`, by turns (2026-12-29).
Both pass on the reference machine's card. It is not load alone either, as the host stood at 17 to 30 in these rounds and
no round differed. Not looked into: which part of `Replica::settled` stays open, or whether a view settles between two
frames and its epoch moves on before the frame drawn is judged, frames being slow here.

`darkened-actors` failed in 1 of 6 rounds there and 3 of 6 at the parent, by "the client did not report 'mark
connect-to-playable:'". Its join was playable only after 30.2 s in a run that passed, so that one looks like load.

## Done-when
- What keeps the two coarse views from settling in software is named, and they are judged there, or the harness says
  before it starts that they need a card.
- A run whose client joins late says so, and does not look like a darkened run that failed to catch its fault.
