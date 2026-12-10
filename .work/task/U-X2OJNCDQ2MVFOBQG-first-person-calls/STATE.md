---
phase: finalize
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - 'the strike''s upward aim is capped by a content value, so no face of the striking arm comes within the near-plane clearance at any pitch: the first-person sweep test covers the strike over the full pitch range'
  - an own actor of a kind whose content names no first_person.hides draws no part of its body in first person, tested with a non-doll kind
  - a build the server refuses cuts the own swing short when the refusal arrives, so the own view matches what others see (D-XBNNKJR7UBBUIRZK), tested
  - CI green on the branch; shots of the capped strike and a refused swing through dert
---

# task/first-person-calls

## Purpose
Apply the owner's first-person calls (drive-calls/2026-12-10-first-person): cap the strike's upward aim, hide the whole own body of a kind with no hides list, and cut a refused swing short so the player sees what others see.

## Scope
In: cap-aim (a content limit on the strike's upward aim, checked at load, and the first-person sweep holding every strike to the clearance); hide-own (an own actor of a mob kind draws nothing from its eyes); cut-swing (the client cuts its own strike short when the server's word says its build took no effect, with no wire change).
Out: feet-pitch and the eyes option (the owner confirmed both as they are); any change to the wire or to the server's judging; the strike seen by others (it already plays only when a build lands, D-N6QU5CUSP5XM562R).

## Context & constraints
- The near plane's corner stays outside `FIRST_PERSON_CLEARANCE_METRES` (0.1 m, D-AU2CCJZVZMBZ6TH4); before the cap the strike came within 0.092 m at 30 degrees up and 0.0014 m at 85.
- The strike's aim bones are content (D-I6VP3EWLJR2UUE7C), so the limit sits beside them as `action.aim.up_limit_degrees` (0 to 90, checked at load).
- The client knows a build failed from state it already hears: the header's `applied_seq` and `refused_seq`, and the own actor's `last_build` age (D-N6QU5CUSP5XM562R). A build stamped for tick S took effect iff the last build landed at a tick at or after S.
- A cut strike fades out over the layer's own fade (90 ms in the base doll) from where it stands, rather than vanishing.

## Next
Lead: run CI on the branch, merge, and take the Harvest records. The owner judges the cap's value (25 degrees), the cut's fade-out, and the shots.

## Evidence
- Criterion 1 (cap-aim): `content/packs/mork.body.libsonnet` sets `action.aim.up_limit_degrees: 25`; `core/src/content/dolls/validate.rs` checks it in 0..=90 at load (`content::dolls` tests: 0 and 90 load, 91 and a missing key are refused); `compose.rs Doll::aim` takes `pitch.min(up_limit)`. `core/tests/first_person.rs` now holds every strike, at every pitch from -90 to 90 degrees, to the clearance, with no exemption: 52688 frames, nearest 0.10060 m (strafing, 25 degrees, Break, frame 5) against 0.1. Per pitch the nearest strike is 0.110 m at 20, 0.1006 at 25, 0.103 at 30, 0.108 at 35, rising to 0.169 from 70 to 90. `core/tests/doll_gaits.rs` checks the shoulder turns by the pitch below the limit and by the limit above it (0.4, -0.4 and 1.2 rad), its world turn exact to 1e-6.
- Criterion 2 (hide-own): `ActorTable::pump` skips the own row of a `Figure::Mob` kind seen from its eyes. `capi/src/remotes/tests.rs` `the_own_actor_is_drawn_stands_where_told_from_its_eyes_and_strikes_at_the_click` puts the own actor in a mob kind: one row seen from outside, none from its eyes, the camera still standing where told.
- Criterion 3 (cut-swing): `Remotes::hear_own_build` cuts the own strike (`ActorTable::cut_action`) when `applied_seq` reaches the build's seq, or `refused_seq` names it, and the last build did not land at or after its tick; `doll::Action::weight` fades a cut strike out over the layer's fade and `end` drops it then. Tests: the capi test above (an echoed build plays on; a denied Place is not cut before the word, is cut at it, is at half its weight half a fade later and gone after a whole one; a refused input is cut likewise); `server/tests/doll.rs` `two_watchers_see_a_place_and_a_break_start_on_the_tick_the_edit_lands_and_alike` (each applied build's own strike stands uncut; a second break of the same voxel swings at the click, is cut once the server's word comes, the watchers see no strike, and the server counts one `Denied::Empty`).
- Criterion 4: shots at http://10.11.1.15:8765/_/s/3q4tbu64z4 (scratchpad U-X2OJNCDQ2MVFOBQG/shots): the capped strike looking 43 degrees up, the same with the cap lifted to 90 for comparison, an applied break 216 ms after its click (arm out) and a denied one 205 ms after (arm already faded). The two break shots came from a scratch client patch, not committed, that sends the second scripted break to the first's voxel and shoots after it. CI: the lead's.
- Checks on the branch: `cargo build --workspace --tests` clean; `mise run check` passes (46 s of 60); touched tests pass: mork-core first_person, doll_gaits, actor_table, doll, content::dolls and content::view (57/57), mork-capi remotes (4/4), mork-content dolls (2/2), mork-server doll (3/3).
- CI 48554308402 green on the branch (76 of 105 s), after the lead merged main in (build and check clean). Lead's review of the diff: sound; the hide tests the mob figure, not an empty list (in the decision's Consequences). Merged ecf4f170.

## Harvest
- [x] decision (D-XBNNKJR7UBBUIRZK, amended): amend D-XBNNKJR7UBBUIRZK: a build that takes no effect no longer swings on; the own strike is cut when the server's word arrives, fading over the layer's fade (the owner's cut-swing, 2026-12-10).
- [x] decision (D-AU2CCJZVZMBZ6TH4, amended): amend D-AU2CCJZVZMBZ6TH4: the strikes are held to the clearance at every pitch, their upward aim capped by the doll's `action.aim.up_limit_degrees` (25 in the base doll), in place of "up to a moderate upward aim".
- [x] decision (D-N6QU5CUSP5XM562R, amended): amend D-N6QU5CUSP5XM562R: the own actor's strike starts at the click and is cut by the header's seqs with `last_build`, so the own view ends as others see it.
- [x] decision (D-PHVFWONGEEIDBXX5): record hide-own: a kind whose content names no `first_person.hides` (a mob's) draws nothing of the own body from its eyes.
- [x] backlog (B-BZ6MUOPO3OJYZXSB): the 25-degree cap clears the near plane by 0.6 mm (0.10060 against 0.1); a change to the jab, the arm or the eye may need it lowered, which the sweep test will say.
- [x] backlog (B-AAVDLNVTO6BCGBSV): the cut follows the newest build only: of two builds sent close together, an earlier one landing late stands for the newer, which then swings on though denied. Per-build tracking would need the seq of the landed build on the wire.
- [x] backlog (B-ZHS54C5ASIUVHQIZ): the eyes shot can only take the first scripted build, so a denied swing cannot be shot without a scratch patch; a scripted option to aim a build at a voxel already emptied would make it a scenario.
- [x] perf: off the frame's cost: the cap is one `min` per doll pose; the cut check is a few integer compares per told frame for the own actor only; the hide skips work. No timings judged.

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 the three calls implemented and tested; shots taken
- 2026-12-10 phase execute → finalize
