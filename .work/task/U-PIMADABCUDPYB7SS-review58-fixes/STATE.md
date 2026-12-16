---
phase: finalize
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-16
success_criteria:
  - Findings 2, 3, 4, 6, 7 and 8 fixed in the records as the report's Fix says, each check against the code
  - 'Finding 5: actors_datagrams renamed to a client-tick name through its consumers, the reported measurement keys preserved; check, analysis and test pass'
  - D-O6BDOCIVQ4Z5N5CU, D-4OTYUR435IV4DNRU, D-REOPG6HUGDUPRJMU and D-2W3D3VATSZJSG4YY raised to structural with the refs the report names; dev-proc check ok
---

# task/review58-fixes

## Purpose
Carry out overarching review 58's findings 2-8 and its four structural raises (report .work/milestone/U-B532JDNQTHES4YSY-horde/review-overarching-2026-12-16.md).

## Scope
In: findings 2-8 of review 58 and its four structural raises.
Out: finding 1 (the drive's review cadence and merge ledger), which is the lead's.

## Context & constraints
Either side of a finding can be wrong, so each claim is checked against the code. Durable records hold only the why plus refs. The externally reported measurement keys (`interest.*`) stay as they are.

## Next
Merge after astra's round 2

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Findings 2, 3, 4, 6, 7, 8 and the four structural raises (D-O6BDOCIVQ4Z5N5CU, D-4OTYUR435IV4DNRU, D-REOPG6HUGDUPRJMU, D-2W3D3VATSZJSG4YY): each claim checked against the code and the report right on each. 2: D-SRAKWAAKX66M42PW, D-4OTYUR435IV4DNRU, D-REOPG6HUGDUPRJMU and D-WVI7RZ4E2DOVIKAN name ActorHandle's generation (server/src/mobs.rs, sim.rs despawn_mob compare it; desk.occupant maps the wire incarnation to a handle and stays as is); the slot hold is server/src/actors.rs hold_ticks. 3: L-LV4XWVD3MPHJB3NI and D-NTKW5HHXYHUXCDWG amended to part zero and the told wire's bounds; the told Harvest line ticked. 4: D-KVS3DS6QHWFJRKUP records the nearest-to-eye rule (own first, distance, id; slotless fallback; ineligible apart from beyond-bound), D-SQ2DTK2XMIEMFHXM's context qualified, the two source comments (core/src/replica/lights.rs, capi/src/lights.rs) now cite D-KVS3DS6QHWFJRKUP. 6: horde DESIGN.md and STATE.md and told STATE.md mark the inventory as the pre-told baseline. 7: B-YPZKNWQ6F4WOIWVI narrowed to worker scratch. 8: devtools Next drops the rejoin question; B-W362CNPYXLJNOCTV no longer exists. dev-proc check ok.
- Finding 5: `actors_datagrams` and its accumulator `Tally::datagrams` are now `actors_client_ticks` and `client_ticks` (server/src/stats.rs, its test, server/tests/allocation.rs, server/tests/support/world.rs `hold_horde` and its comments). `actors_parts` stays the datagram count; the reported keys `{name}.interest.within|told|untold|parts` and the stop's "told: client ticks N parts N" line are unchanged (the line already agreed). On 58817c33: check (24 s), analysis (11 s) and test pass, 1,468 tests, suite 117 s of its 151 s budget (unmeasured on the build host); CI run 49810737589 (linux, windows, windows-run) succeeded.
- Merged ab9bc5bb after two astra rounds (the last sentence fixed by the lead to astra's wording); merged check, analysis and test pass (suite 95 s of 151 s); branch CI 49810737589.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-16 initialized
- 2026-12-16 phase initialize → execute
- 2026-12-16 astra round 1 doc corrections applied: ActorHandle refs, D-WVI7RZ4E2DOVIKAN stall sentence, baseline date
- 2026-12-16 phase execute → finalize
