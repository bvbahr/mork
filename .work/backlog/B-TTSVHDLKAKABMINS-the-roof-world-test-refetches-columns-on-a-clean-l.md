---
created: 2026-12-11
---

# B-TTSVHDLKAKABMINS The roof world test refetches columns on a clean link under host load

## Why
`roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again` (server/tests/world.rs:851) failed twice at load average about 41 with "a clean link's client fetched columns again" (17, then 15, not 0), passing on each rerun; logs /scratch/agent1/mork/U-UVD73EANMUOS64WU-test-roof-fail.log and -fail-2.log. A test that flakes under load costs every merge a rerun and hides a real refetch. Either the client legitimately refetches when ticks slip (the test's premise is wrong) or a digest race refetches (a bug). Seen by task/digest-gate U-UVD73EANMUOS64WU.

## Notes
TODO
