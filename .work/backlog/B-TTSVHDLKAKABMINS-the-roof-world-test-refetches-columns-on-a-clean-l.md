---
created: 2026-12-11
---

# B-TTSVHDLKAKABMINS The roof world test refetches columns on a clean link under host load

## Why
`roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again` (server/tests/world.rs:925; its clean-link check in `roof::World::lay_and_lift`, :903) failed twice at load average about 41 with what now reads "the client fetched {n} columns again" (17, then 15, not 0), passing on each rerun; logs /scratch/agent1/mork/U-UVD73EANMUOS64WU-test-roof-fail.log and -fail-2.log. A test that flakes under load costs every merge a rerun and hides a real refetch. Either the client legitimately refetches when ticks slip (the test's premise is wrong) or a digest race refetches (a bug). Seen by task/digest-gate U-UVD73EANMUOS64WU.

## Notes
- This check is none of the empirical margins D-XZPKTZAKR3B25SHE names, and its rule holds: "One that flakes moves to a measured figure; it gains no slack". Fix it as the walk's stalls were, as a reported `roof.clean.column_refetches` figure or a wait ordered by events, not by slack or a rerun. Since task/roof-phase the same check runs inside `scenario::world`, where a failed check breaks the measured run (tools/harness/src/scenarios/mod.rs#world_figures). Overarching review 36, finding 4.
