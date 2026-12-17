---
phase: finalize
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-18
success_criteria:
  - 'CI no longer fails on the undrawn steps'' time: CI_TEST_BUDGET_SECONDS and its check are gone, and D-4DCUEZRCVRYPM5K4 no longer names a CI guard'
  - A named suite runs world crowd and night's two scenarios unchanged, by one mise task, and reports pass or fail per test
  - 'Its triggers are recorded where the lead reads them (AGENTS.md drive and review steps, EXEMPTIONS.md): before each overarching review, and on a merge touching light, allocation or the crowd''s hunt; a failure blocks the next counted merge'
  - The ordinary suite's time and test set are unchanged by the named suite
---

# task/suite-provisions

## Purpose
Apply the owner's 2026-12-18 answers: drop CI's time guard (suite-budget sheet, ci-guard: drop) and run the tests ignored under ope_0401 in 44c89f06 as a named suite (suite-coverage sheet, named-suite), so the cheaper ordinary suite keeps their checks.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- CI_TEST_BUDGET_SECONDS, its check and the undrawn-step accounting are gone; D-4DCUEZRCVRYPM5K4 names no CI guard (151 s measured budget untouched). mise run suite-named on the build host: night a_watchers_frames_allocate_nothing... PASS 6.5 s, night every_client_sees_the_glowstick... PASS 19.1 s, world crowd PASS 27.9 s (3 passed, 54 s). Triggers in AGENTS.md Drive 'named suite' and EXEMPTIONS.md. timeout 10m mise run test: green, 111 s of 151 s, no test source changed so the ordinary set is unchanged.
- branch CI 50182955596 green; suite-named on the build host: 3 passed (carrier 6.5 s, glowstick/hunt 19.1 s, crowd 27.9 s); astra review: merge, two low wording findings fixed; no #[ignore] or test source changed, so the ordinary set is unchanged

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-18 initialized
- 2026-12-18 phase initialize → execute
- 2026-12-18 suite-named task added; CI guard dropped
- 2026-12-18 phase execute → finalize
