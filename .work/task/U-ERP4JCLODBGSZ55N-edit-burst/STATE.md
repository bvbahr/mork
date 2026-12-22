---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - 'The world scenario measures an edit burst denser than the harness dig''s, apart from the steady figures: the server''s own tool at its cap and eight players building, each checked to have done its share.'
  - The busiest player's rate in that burst is within 500 kbit/s, judged as the owner answers, by the fix they choose.
awaiting: owner
awaiting_since: 2026-12-22
---

# task/edit-burst

## Purpose
A player on the connection the owner named keeps within 500 kbit/s while others build as fast as the rules allow: the heaviest building is measured, and what breaks the limit is mended.

## Scope
In: the edit burst of the world scenario and its checks; the fix the owner chooses (step 1 in the client, step 2 one message a tick, step 3 far actors giving way); the limit's entry in tools/harness/trials.json, with the fix.
Out: the steady uplink and the joins' rates (task/link-budgets), any change of a limit.

## Context & constraints
- Split from task/link-budgets (U-2EF3AOO3THK7NDPC, its third criterion) on 2026-12-22, when the verification of that change found new faults in its fixes.
- The design and the owner's questions: drive-calls/2026-12-22-edit-bursts of the shelf.
- The measurement is built on branch task/link-budgets at 7197df1c, unmerged. It reads 1040 to 1660 kbit/s for the busiest player. Open there: the callers' stop guard is made only after all 24 are spawned, so a failed spawn hangs the run (briefs/link-budgets-verify-result.md); the uplink's raising is redone on task/steady-uplink, so take only the burst from it.
- The uplink in a burst reads 57 to 81 kbit/s, over the steady limit of 64. Whether that limit covers a burst is not settled; measure it after step 1 before asking.


## Next
Hold: the owner's answers on fix-plan, beside-horde and how-judged, drive-calls/2026-12-22-edit-bursts of the shelf

On the owner's answers: step 0 brings the burst's measurement over, with the stop guard first, then the steps they chose.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
