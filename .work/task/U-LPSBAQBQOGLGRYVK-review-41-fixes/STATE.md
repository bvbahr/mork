---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - Review 41's Should and Nit findings (review-overarching-2026-12-11g.md) carried out, or each one's disposition recorded where it cannot be
  - dp check, check and the suite pass
---

# task/review-41-fixes

## Purpose
Carry out overarching review 41's findings (`review-overarching-2026-12-11g.md`), so what mork says about itself
matches what it is again.

## Scope
In: findings 1 to 8 as the report's dispositions say: record and doc fixes, a comment's wrap, measure-test.sh's
header. This is lead work on records, so shared records are edited here.
Out: the fog's behaviour (finding 1's lit-cave case is the owner's call on the fog-soften sheet); finding 3, the
owner's call on a sheet; the sheets themselves, which the lead writes.

## Context & constraints
- Records name hosts only by role.
- A closed unit's history is not rewritten; what still shows on main is fixed.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
The criteria hold; the lead reviews and merges, puts findings 1 and 3 on their sheets, then finalize harvests the
Harvest.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Finding 1: D-UHPLHWSKSBGO7K5L's first Why bullet and slice/night DESIGN's "Fog in caves" now say the lit cave
  fades to the dark only short of the fog's last stretch, and is hidden in the sky over it; `client/src/sky.h`'s
  `SkyUniforms::sky` comment is rewrapped. No shader or content changed.
- Finding 2: the project Log's last line records each tracer's hand-off as found: the demo worktree is checked out
  and built at dde7b668 (the devtools-tracer client half's merge record, after sector-cull's 840e3908), but the
  running demo server's process started on 2026-12-10 and runs a binary since replaced on disk, so neither tracer is in
  play; README.md's devtools section came with the client half (109c0b18); the milestone folder holds only
  `tracer-night.md`, and no direction review is logged after night's. devtools' `PLAN.md` splits step 1 into the
  merge (done, both halves) and the demo server with its note and direction review (open); devtools-tracer's Next says
  the client half is merged and play waits on the server's restart.
- Finding 5: the project Log gains the "opened" lines in place: pump-worst and no-display-refused after pump-live's
  merge (e63ff43a, 873f6b7a, both before review 40's records merge), fog-soften after review-40-fixes opened
  (88cc3781).
- Finding 3: nothing to fix; the records stand and landed history is not rewritten. Whether a branch may edit records
  other than its own unit's is review 41's owner call 2, for the lead's sheet.
- Finding 4: pump-worst closed (5fca7fff) before its branch was fixed, so its Why stays as it was in history; on main
  no document holds its line (`rg "composing 300"` finds nothing), so there is nothing left to rename. B-XWAN's check
  is not small: it would fail on main at once, as the open units' documents (limits, night, the milestone's PLAN, the
  project) name the reference machine as where a measurement ran, which is B-THWL2U7EGBVZKMYO's sweep or the owner's
  narrowing. B-XWAN now says so in one note instead of two that contradicted each other.
- Finding 6: `scripts/measure-test.sh`'s header claims the render path only of the stamped drawn runs its loop
  greps (frames.sh, ui-screen.sh, play.sh) and says bundle-run.sh's drawn list is not checked against the scripts
  that draw; the bundled refusal it already claimed (budget_run_display) stands. Code unchanged.
- Finding 7: devtools' DESIGN Risks bullet now says the clicks option presses keys (task/devtools-tracer) and that
  the key-timing learning is written against L-NAOHFXKG7EB6FDVD's lag when harvested; the Problem section stands.
- Finding 8: B-NNFF's Why clause and last note, and B-XWAN's scheduling notes, rewritten in place as the report says.
- Criterion 2, on the build host at cb663a38 (the last code or script change): `dp check` ok; `env -u MORK_OUT mise
  run check` passed (44 s of its 60 s); `mise run test` passed (855 Rust tests run, 855 passed, 9 skipped; unit-test
  1461 checks, ui-test 600, 0 failed; 94 s of 151 s, unmeasured).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf (in the closing commit): none; this unit changes records, a comment and a script's header, no code that runs in the game or the
  suite
- [x] process (on drive-calls/2026-12-11-fog-soften, lit-cave) (finding 1, review 41's owner call 1): whether a glow- or block-lit place with no sky light should turn
  toward the sky over the fog's last stretch is the owner's call; the lead adds it to the fog-soften sheet beside its
  look and crown questions
- [x] backlog (B-JDMRHNF6XDQ5YYTL) (finding 2, only if the lead cannot do it at the next merge): the tracer hand-offs of task/sector-cull
  and devtools-tracer's client half (the demo server restarted on a build that holds them, a note beside the milestone,
  a direction review)
- [x] process (on drive-calls/2026-12-11-review-41, branch-records) (finding 3, review 41's owner call 2): keep AGENTS.md's rule that only the lead edits records other
  than a branch's own unit's, or allow it; the lead puts it on a sheet (recommended there: keep the rule)
- [x] process (in the closing commit) (finding 5): a unit's opening commit carries the new unit's `Work:` line first, and the project Log an
  "opened" line, so `dp dig` on the unit starts at its opening
- [x] process (in the closing commit) (finding 4): a host name copied into a unit by `dp new --from` reached a closed unit's history
  unfixed; B-XWANJNOWSNDY73G7's check waits on B-THWL2U7EGBVZKMYO, so until then the lead reads a new unit's copied
  text for host names at its opening
- [x] backlog (B-4KMG5G4TFWBF2BCX) (finding 6, the lead's pick at finalize): a check that bundle-run.sh's drawn list names every run whose
  script draws, which task/no-display-refused left out as optional and no item tracks (B-HYBVQ3IN6YLZISO6 is the
  unstamped evidence runs, not the list); the header no longer claims it
- [x] process (dropped) (finding 7): none beyond the fix; a Risks bullet a later unit retires is rewritten by that unit
- [x] process (dropped) (finding 8): none beyond the fix; PILLARS' Zero drift already says to replace superseded text

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 phase execute → finalize
