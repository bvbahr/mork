---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - a measured run waits for a quiet host before it takes the exclusive measurement lock, and judges the load again under it, so builds under flock -s are not blocked while it waits
  - 'the owner''s call holds: a measured run starts only on a quiet host (D-4DCUEZRCVRYPM5K4, quiet-rob1 = wait-quiet)'
  - the scripts' comments, AGENTS.md and the records that describe the wait say what the code does
  - CI green
---

# task/quiet-before-lock

## Purpose
The suite's measured run waits for a quiet host without the measurement lock, then takes it and judges the load again under it, so builds that hold the lock shared are not queued behind its wait.

## Scope
In: scripts/budget.sh (budget_wait_quiet's take, budget_wait_lock, budget_lock_held read from fdinfo, budget_lock_shared, which deploy.sh's build shares), scripts/test.sh (`--measured`: the suite takes its lock itself, as deploy does), mise-tasks/test, stamp-test's proof of the take, and the comments, mise.toml and AGENTS.md that describe the wait.
Out: deploy's runs on the target, which wait under deploy's `locked exclusive` (B-AHDLGENGYCIIONZC); D-4DCUEZRCVRYPM5K4's text, which is the lead's (Harvest).

## Context & constraints
The owner's call stands (D-4DCUEZRCVRYPM5K4, quiet-rob1 = wait-quiet): a measured run starts only on a quiet host, bounded by TEST_QUIET_WAIT_SECONDS. Only the mechanism moves. A caller's `flock -x` cannot be waited before, so the suite takes the lock itself: `mise run test --measured`, bare.

### Origin
Promoted from backlog: B-UCR4M424T5FAWCH3 A measured run waits for a quiet host before it takes the measurement lock, and checks again under it

### Why
A measured run that waits for a quiet host while holding its host's exclusive measurement lock blocks every shared-lock build and the judged suite for as long as another project loads the host (40+ min on 2026-12-09), so agents' work stalls while the measurement gains nothing.

### Notes
- 2026-12-09: with another project loading rob1 (load 18 on 8 cores), mesh-p50's measured run held flock -x for 40+ min waiting for quiet, and every flock -s build (the keys-stop debugger, validate-one-way's targeted test) and the judged suite run queued behind it. scripts/test.sh's budget_wait_quiet waits while holding the lock by design (D-4DCUEZRCVRYPM5K4, owner quiet-rob1 = wait-quiet). Waiting before taking the lock, then judging the load again under it, keeps the owner's call (a run starts only on a quiet host) and lets builds through. Changes D-4DCU's mechanism, not its call; found by task/mesh-p50 and the lead's harness census.
- Related, not merged: B-AHDLGENGYCIIONZC judges every measured run by the host's load; this item, which blocks builds now, does not wait for it.
- From task/reference-machine: for deploy runs the wait belongs on the target, not on the build host (see B-AHDLGENGYCIIONZC's note). mesh-p50 hit this on rob1 2026-12-09: a measured run waiting for quiet under flock -x held every flock -s build for up to an hour.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
CI on task/quiet-before-lock, then review and merge by the lead. The first `mise run test --measured` on the build host (next overarching review or milestone measure) shows the wait in use.

## Evidence
- Criterion 1 (wait before the lock, judged again under it, builds not blocked): `budget_wait_quiet … take` (scripts/budget.sh) samples without the lock, takes it exclusively on descriptor 9 once the host is quiet (budget_wait_lock, bounded by what is left of the wait), samples again under it, and on load lets go and waits again within the same TEST_QUIET_WAIT_SECONDS. test.sh `--measured` holds the lock shared only through its builds, lets go, then waits with take. stamp-test proves it locally (`mise x -- scripts/stamp-test.sh`, exit 0): a stand-in stamp.sh giving shares quiet, loaded, quiet, quiet saw the lock "free held free held" at its samples, the run said it let go and waits again, and started holding the lock exclusively; a take on a lock others hold, with no time left, is void.
- Criterion 2 (owner's call holds): the run still starts only after a quiet sample, now one taken under the lock; governor not powersave is void at once; a host not quiet (or a lock not free) within TEST_QUIET_WAIT_SECONDS is void; budget_judge still voids load during the run. A run under a caller's exclusive flock, which would be measured without the wait, is refused (checked by hand: exit 2 with the pointer to `mise run test --measured`); so is `--measured` under any caller's flock, on CI, or with no MORK_MEASURE_LOCK.
- Criterion 3 (docs say what the code does): budget.sh's and test.sh's comments, budget_judge's "for a judged run" lines, mise.toml's TEST_QUIET_WAIT_SECONDS note, mise-tasks/test and AGENTS.md's test line rewritten; D-4DCUEZRCVRYPM5K4's wait bullet and its Consequences' queueing line are the lead's (Harvest). PILLARS.md ("waits for a quiet host before it starts") still holds.
- Criterion 4 (CI green): run 48231345404 on 23af39ed, linux and windows jobs green (exit 0). An earlier run, 48231293426, on the commit before a comment-only reflow, was cancelled by this unit, against the drive's rule (the lead's brief) never to cancel a run in flight.
- shellcheck (as check.sh runs it) clean on budget.sh, test.sh, stamp-test.sh, mise-tasks/test, world.sh, deploy.sh.
- B-AHDLGENGYCIIONZC: left simpler. Its target-side wait can be `budget_wait_quiet … "$MORK_MEASURE_LOCK" take` inside the bundle's run instead of deploy's `locked exclusive` wrapper, since budget_lock_held now sees a lock a run took on its own descriptor (Harvest: its own backlog line).
- Review fixes (Fable): one shared take, `budget_lock_shared <who> <lock file>` in budget.sh on descriptor 9, called by test.sh and deploy.sh; AGENTS.md's test line closes its parentheses; budget_judge's comment reflowed; task/suite-stamp's criteria 4 and 5, Next and wait context say `mise run test --measured`, bare, and the line under the lock. CI 48232951005 at 5347b443: green (linux 7m25s, windows 3m59s); shellcheck clean and stamp-test exit 0 locally.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: amend D-4DCUEZRCVRYPM5K4's mechanism, not its call. The wait bullet: "A measured run (`mise run test --measured`, bare; the suite takes the lock itself) waits for a quiet host before it takes the lock (owner, 2026-12-08, quiet-rob1 = wait-quiet): its builds hold the lock shared; then it waits without it until other processes used at most the 7 % over a 10 s sample, takes it exclusively and samples again under it; load back by then lets go of the lock and waits again. The whole wait is bounded by TEST_QUIET_WAIT_SECONDS, an hour; a host not quiet, or a lock not free, by then leaves the run void." Consequences: drop "While a measured run waits, mork's deploys' builds and the builds that take the lock shared queue behind it, for up to an hour"; add "While a measured run waits, mork's own builds go on and count as other processes' load, so the lead runs it with nothing else of mork's building; once it holds the lock, builds queue for one sample and the suite's run." Add scripts/stamp-test.sh to refs if wanted.
- [x] learning: /proc/<pid>/fdinfo/<fd> lists the flock locks held through that descriptor, so a lock a shell took with `exec 9>> f; flock -x 9` is seen under the shell; /proc/locks names the pid of the flock(1) that took it, which has exited. budget_lock_held reads fdinfo of the run and its ancestors.
- [x] learning: Linux flock gives a waiting exclusive request no preference: new shared holds are granted past it, so a steady stream of `flock -s` builds can keep a measured run from its lock; budget_wait_lock bounds that by what is left of the wait, and the run is void past it. The caller's `flock -x` of the old form had the same exposure, unbounded; now it is bounded and ends void.
- [x] backlog: deploy's runs take the target's lock themselves with `budget_wait_quiet … take`; budget_wait_quiet loses its wait-under-the-caller's-lock mode and deploy its `locked exclusive` wrapper.
- [x] backlog: fix B-AHDLGENGYCIIONZC: drop its note "inside deploy's command line ahead of its flock" and its "Related, not merged: B-UCR4M424T5FAWCH3" line.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 phase execute → finalize
