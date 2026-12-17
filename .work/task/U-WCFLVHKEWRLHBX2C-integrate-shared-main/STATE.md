---
phase: execute
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-17
success_criteria:
  - 'A run that finds origin''s main advanced from its integration commit (or its log commit) by commits that change only .work/ resumes: it waits for the integration commit''s CI, prunes, and commits its log record on origin''s main, pushing only that record'
  - A run that finds origin's main advanced by anything else (a code commit, a merge commit, a rewrite) still refuses, naming it, with nothing written
  - integrate-test covers both, sharing existing fixtures; the integrate step's time before and after (three runs each) is reported, the suite being at 150 of 151 s
---

# task/integrate-shared-main

## Purpose
Two sessions push main (the drive and the owner's agent2 session); integrate must finish its merge when the other pushed records on top meanwhile, so a merge is never left unlogged and unpruned.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-EXWTFXQ35LJRDH44 integrate cannot finish when another session pushes records on top

### Why
TODO: the need or problem, and who has it.

### Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

### Notes
2026-12-17: the owner's agent2 session pushed f50925b7 (records) onto main right after integrate pushed 54333a4c. integrate stopped at assert_origin before CI, prune and log, and a run again refuses ("origin's main … is not 54333a4c, nor behind it, nor its log commit"). Finished by hand with the harness's log-line. With two sessions pushing main, integrate should accept origin's main advanced from the integration commit by commits of records alone, log on top of it, and never push them as its own.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- origin's main past the merge by single-parent commits of records is accepted and the log commit goes on top of them alone (harness integrate origin, tools/harness/src/integrate/origin.rs: Rust cases for every standing, a code commit, a merge commit and a rewrite refused naming the commit). integrate-test: code (records pushed during CI; then more past the log), hook (records before the committed-but-unpushed run, again before the third: the record rewritten from the saved line on each) cover the resume; ahead and ahead-ci (code commit past the merge, before the run and during CI) cover the refusal, naming the commit; the ancestry, intruder and gate cases pass unchanged. Gate: check, analysis, integrate-test, 10m test all green (suite 126 s of 151 locally; integrate step 22 s here). integrate-test wall, three alternating runs, unmeasured build host: before 20.4 20.3 20.1 s, after 21.6 20.4 21.3 s (about +0.8 s, +4%); no new fixtures, no new full runs
- review round (astra), each finding and its proof: (1) a commit that fails after the records were taken in: integrate-test hook, commit-fails run with main at their commit, then the run again names the merge by the integration commit noted for that HEAD (mutation without the note fails the case); (2) adoption swaps the ref against the expected HEAD after assert_checkout (before and inside adopt), and the log's parent is the verified origin SHA, not a re-read HEAD: log-commit check in every log run, intruder cases unchanged; (3) rewinds: harness origin takes the tip seen and HEAD/the log's base, Rust case a_rewind_of_origin_is_refused_whatever_it_rewinds_to, integrate-test hook rewind-after-adoption run (refused, origin keeps the rewound main, nothing pushed); pushes bound by --force-with-lease to the expected SHA after harness fast-forwards; (4) the adopted log is re-read by cadence before replay or generation: integrate-test fix, the other session logged the merge, no record of the run's own, nothing pushed. Gate green (suite 127 s of 151); integrate-test wall, three alternating runs before/after: 20.5 20.0 19.3 / 20.6 23.5 23.5 s (+2.5 s mean). The earlier harvest (cadence read once) is resolved by (4)
- re-scoped round (verify 5-7): (5) adoption is one git operation, merge --ff-only after assert_checkout (reset --keep only for the run's own unpushed log commit, which origin does not hold), HEAD checked equal to the verified sha; a stop leaves the old main (hook cases b-d, L runs) or the new one with its note (hook commit-fails run, retried); (6) the adopted log is read before the prune: integrate-test fix has a red completion record from the other session, branch and builds kept, nothing written, command fails; due has a green one (no second record, branch pruned); (7) GIT_NO_REPLACE_OBJECTS=1 in integrate.sh and the harness's git wrapper: integrate-test ahead hides a code commit by a replace ref and is still refused (fails when both settings are removed). Gate green (suite 125 s of 151); integrate-test three alternating runs against 506ab8f4: 6.48 6.56 6.41 / 6.46 6.66 6.54 s wall (+0.07 s mean)

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: integrate reads the cadence (count, review) once, before it takes in the other session's records; a review reset they push meanwhile is not re-read for this merge's count

## Log
- 2026-12-17 initialized
- 2026-12-17 phase initialize → execute
- 2026-12-17 coded harness integrate origin and commits, integrate.sh adopts origin's records before the log commit; tests folded into code and hook, ahead/ahead-ci made code commits
- 2026-12-17 review round: integration noted across adoption, ref swap against the expected HEAD, rewind and lease binding, adopted log re-read
- 2026-12-17 re-scoped round: ff-only adoption, adopted cadence before prune, replacement refs ignored
