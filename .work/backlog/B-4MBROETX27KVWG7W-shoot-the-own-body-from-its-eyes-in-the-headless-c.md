---
created: 2026-12-10
---

# B-4MBROETX27KVWG7W Shoot the own body from its eyes in the headless client, deterministic by tick

## Why
The windowed client's --eyes shot is timed by the window's clock (a fixed delay after a scripted build), so it can miss the strike's frames on a slow host.

## Notes
From task/first-person (U-6JQWEWDZRKE324OF). Once the headless client draws actors, it can draw the own body from its eyes at a tick, as its other shots are.
