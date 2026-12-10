---
created: 2026-12-10
---

# B-WFJSH6YEFUK3QFE3 CI shots of base content are taken at dusk: pin their hour where the light is not the point

## Why
TODO: the need or problem, and who has it.

## Notes
Base content's day starts at 19:00 (`content/packs/mork.day-cycle.libsonnet`, start_hour 19), dusk with the sky level about 10.6, so every existing CI shot that uses base content is now taken at dusk. Decide per shot whether it should pin its hour (as `content/sets/day.jsonnet` does at 12) so a shot shows what it is about, not the light. From task/day (U-5RFBKF3TATFB4GUA).
