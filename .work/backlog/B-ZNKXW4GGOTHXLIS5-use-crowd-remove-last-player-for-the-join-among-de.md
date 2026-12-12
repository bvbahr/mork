---
created: 2026-12-12
---

# B-ZNKXW4GGOTHXLIS5 Use Crowd::remove_last_player for the join-among departure too

## Why
The crowd carries two copies of the last-player departure, which have identical ordering requirements and so drift apart.

## Notes
- Overarching review 43, finding 10 (the new helper and its existing caller were not reconciled). In `server/tests/support/world.rs` the departure at about lines 436-447 (the join-among phase) and the added `Crowd::remove_last_player` at about 465-473 (for `server/tests/world.rs`) both pop the last client, disconnect, pump to Closed, drop it and wait for its seat to be free.
- Do: the join-among departure calls `Crowd::remove_last_player`.
