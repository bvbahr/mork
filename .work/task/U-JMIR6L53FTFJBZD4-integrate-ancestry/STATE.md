---
phase: finalize
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-17
success_criteria:
  - Before the first push, a squash with more than one parent, or an unpublished code commit beneath it, is refused by name; legitimate single-parent records-only commits and already-pushed retries pass
  - Every code commit after the active review boundary needs a counted record or a named, validated exemption; the unnamed legacy forms no longer answer for one
  - integrate-test covers review 66's four ancestry cases and an interrupted-push recovery with each unnamed form; refusals leave origin, checkpoints, sizes and pruning untouched
---

# task/integrate-ancestry

## Purpose
Review 66 findings 1 and 2: integrate's first push must carry only tested or records-only history, and an unnamed exemption must not answer for a new code commit.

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
- Review 66 f1: 'harness integrate ancestry' (before the first push) refuses a merge with other than one parent and any unpublished commit between origin's main and its parent that has two parents or changes code, naming it; unit test a_first_push_carries_one_parent_and_only_records_below_it. integrate-test cases (all green, refusals leave origin, checkpoint, sizes, CI and prune untouched): 1 records-only merge with code second parent refused 'has 2 parents'; 2 logged unpublished code commit beneath records-only merge refused naming it; 3 records-only prefix beneath gated squash goes out (inside the 'blocked' full run, no extra run); 4 code squash with extra parent, tree equals green branch run, refused before any gh call.
- Review 66 f2: Exemption::Legacy answers for no code commit (history) and no review-fix completion; module cases changed (legacy forms now unanswered); 'crashed' fixture attempts recovery with each unnamed form (both refused, nothing written), then a counted record passes. integrate-test: ok. Step time (build host, loaded, wall, 3 alternating runs): before 5.6/5.9/6.5 s, after 6.7/6.3/10.6 s (cpu before 5.8/6.1/6.8, after 6.9/6.6/11.1; third after-run hit load); the cases add ~0.5-0.8 s: 4 refusals and 2 recovery refusals (~0.1 s each), no new fixture template or full run.
- Counted suite run (suite-measure 79a2a1e8, measuring host, other load 3.0/3.8 %): 150 of 151 s; integrate step 17 s (18 at 5b60413d); rust tests 80 s. astra review: both findings closed, merge once measured; CI 50137393185 green.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog: integrate.sh spawns many small harness and git processes per run → B-FJ7NLEZVZDTTAHTI
- [x] backlog: local mise run check passed clippy lints that CI's clippy flagged (cause unconfirmed, so a backlog item rather than a learning) → B-OE25RMLKFGXYLOC2
- [x] backlog: integrate cannot finish when another session pushes records on top of its push → B-EXWTFXQ35LJRDH44

## Log
- 2026-12-17 initialized
- 2026-12-17 phase initialize → execute
- 2026-12-17 ancestry check and named-exemption-only history implemented, tests extended
- 2026-12-17 phase execute → finalize
