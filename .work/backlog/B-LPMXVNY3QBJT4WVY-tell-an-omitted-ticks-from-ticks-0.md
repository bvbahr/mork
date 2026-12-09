---
created: 2026-12-09
priority: '2'
---

# B-LPMXVNY3QBJT4WVY Tell an omitted --ticks from --ticks 0

## Why
options_for_play (client/src/launch.c) tells a run for play by the value of ticks, so --ticks 0, which launch.h says leaves the count to the content, selects play: the player's eyes, a visit that stays, and --viewpoint-shots refused with a message asking for --ticks. The rule as documented (launch.h, L-YRNJK3TXR3K7JSKU) is whether --ticks was given.

## Notes
- Overarching review 8, finding 3.
- Track whether the flag was given for options_for_play; keep 0's content-count meaning in visit_ticks; cover --ticks 0 --viewpoint-shots DIR without --shot in window-smoke or window-play.
