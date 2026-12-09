---
created: 2026-12-07
---

# B-QGG6NUZHNX646FLX A C-side test of dig_rest

## Why
The client has no C harness for dig; dig_rest is tested only through play.

## Notes
client/src/dig.c#dig_rest clears the aim and the wanted build when the player stops digging; nothing calls it outside the window loop (client/src/window_main.c). A subject of unit-test (a dig checks function in client/src/unit_test.h, D-32IIESG6VPTXJMW3) that drives dig through a press, a rest and a press again, and checks no build is asked after the rest.
