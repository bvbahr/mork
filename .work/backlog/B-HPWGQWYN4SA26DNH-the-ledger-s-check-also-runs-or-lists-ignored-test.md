---
created: 2026-12-10
---

# B-HPWGQWYN4SA26DNH The ledger's check also runs or lists ignored tests that start a server

## Why
The suite never runs an ignored test, and `harness ledger` holds only that a listed key names a test, so an ignored test that starts a server or a scripted client and is not listed panics only when someone runs it by name: perf-hud's `world::frame_boundary::bench` came to main that way, its perf figures resting on a bench that could not be rerun until review 34's fix listed it (overarching review 34, finding 1).

## Notes
Beside test-shape's Harvest N1 (review-step3 N1), the other gap between the ledger and what the suite runs. Either the ledger step runs each ignored server test up to support's hold and no further, or it finds the ignored tests that call support's start functions and refuses those it does not list.
