---
created: 2026-12-04
---

# B-LCRKFUSRH743OFQ5 Make the world test's tick bound independent of the Cargo profile

## Why
Some world-test bounds hold in a debug build only because mork-core and mork-server are optimised in dev (D-RST3TMLDWCF77PJZ); a bound coupled to the profile breaks silently when the profile changes.

## Notes
server/tests/world.rs: the tick bounds of the multi-client tests (several clients meshing beside the server; one edit queues 27 mesh jobs) and world::an_edit_costs_the_tick_no_more_than_its_share_of_the_budget (an edit's tick share) hold in debug only with the optimised packages. Bound each test by what it owns, or move its bound to the release run on rob1 as the edit-drawn frame bound was (green-ci, 2026-12-07).
