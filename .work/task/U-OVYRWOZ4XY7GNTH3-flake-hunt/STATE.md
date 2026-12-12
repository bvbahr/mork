---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - Each of the three failures seen 2026-12-12 (steady allocation 60 s wait, link join, world lossy-link edit lost) has a named cause, shown by evidence
  - A real defect is fixed with a test that fails without the fix; a margin that flakes moves to measurement per D-XZPKTZAKR3B25SHE, with no added slack and no fewer threads
  - check passes, and the suite passes on deb19 under the measure lock
---

# task/flake-hunt

## Purpose
Distinguish correctness failures from loaded margins in the three tests that failed on 2026-12-12 at six test threads.

## Scope
In: clean-link tick accounting, steady allocation's walk and hunt, and agreement after lossy edits. Other failures seen under load go to Harvest.

## Context & constraints
From B-43HEZHLN7VXEVTIQ and task/suite-headroom (U-IXPNAXXWYP56L62F). No wider timer, tolerance or lower thread count (D-XZPKTZAKR3B25SHE). The sim skips overrun periods without renumbering (D-ACRGUUGY43XFEXGW); its storage is fixed at startup (D-PSG42SGCEEZ762OS).

## Next
Run the reviewed code at six threads with and without 100 spinners and take a new counted suite on the same code commit.

## Evidence
Logs use the prefix /scratch/agent1/mork/U-OVYRWOZ4XY7GNTH3-. The original reproductions below predate the first code commits; uncommitted diagnostics are not results on the final revision.

- World: CI 48975320822 saw no edit loss. On the baseline (8f1b9e7e) the same short script saw at least two refetches in 150 runs. The conditioner's dice need not drop any particular datagram. The test now keeps editing until a refetch and differing digest, checking the books, hashes and agreement each round. It alternates rock and lamp on a known voxel, never carrying into another chunk, and the HangGuard names the missing outcome.
- Link: on the original code (8f1b9e7e) 40 datagrams were heard over 43 periods. Diagnostics found spans up to 62 without outbox drops or new kernel receive errors. Shared::ticks also had a torn read (0 versus 9 in the concurrent regression); c69fa79b fixes it, but the span mismatch remained. The lifetime bound in c59daa71 could excuse unrelated loss. The sim now reports actual completed ticks in (join_tick, last_server_tick] through its desk. The regression distinguishes equal lifetime totals with a skip inside versus outside that interval; expired history fails explicitly.
- Steady: skipped periods changed the walk, and aim wants accumulated wherever the players ended up. Count inputs across spans, release temporary wants, and budget the full walk rectangle plus independent spawn and aim rings and all their chunks. The test asks for a disjoint aim after the last column. The old hunter spawned on the terrain, not necessarily on the pad: in diagnostics it stood at chunk y = -2 while the player was at -4, mobs_stalled rose every tick and perception stayed NotEvaluated. Fresh characters now enter on fixed seats after the walk. The first and the hunter stand on a raised pad within settled residency, the second is beyond sight. The test checks spawn height and zero stalls, and counts actual ticks for adjacent perception samples and give-up.
- Historical stress: load7.log, b8cf94a2, 100 spinners and six threads: 2/4 steady runs passed, one NoRoom and one Seen 646 to Hidden 649. This was before the aim release (12f99773) and first sizing change (2827ddbf), not evidence on either.
- Historical counted suites: e0e5901f timed out waiting for the hunter to see c0; b8cf94a2 and 12f99773 failed NoRoom. At 2827ddbf 934/934 passed in 136/151 s, other processes 3.3%. That run predates review fixes.

## Harvest
- [ ] learning: tick numbers count periods, not datagrams or sim steps. Count the issued ticks in the same interval; lifetime missed_ticks cannot show which periods were skipped.
- [ ] learning: a test that needs a link conditioner's dice outcome must play until it occurs, with a HangGuard and bounded reusable inputs.
- [ ] backlog: dig's lossy edit test and the roof lossy test assert dice outcomes; give them the edit-until-seen loop.
- [ ] backlog: walk's the_same_inputs_take_every_seat_to_the_same_place (input missed or too early) and two_clients_see_each_other_move_and_leave (SIGTERM) failed under load.
- [ ] backlog: dig's clean-link “round 1 changed nothing” when all builds were ignored or denied.
- [ ] backlog: investigate doll's a_watcher_derives_the_walkers_doll under load; the available log says SLOW without a failure reason.
- [ ] backlog: world's viewer exceeded 19.8 s at 21.9 s in CI 48979337212, passed on rerun.
- perf: tick history uses fixed sim storage and one write per step; counting scans it only on a desk query. The steady test checks zero sim and generation allocations. No game speed claim or budget change.

## Log
- 2026-12-12 initialized, phase initialize → execute
- 2026-12-12 diagnosed link, world and steady; review replaced the lifetime bound, sized all wants, isolated the hunt from the walk and bounded retry voxels.
