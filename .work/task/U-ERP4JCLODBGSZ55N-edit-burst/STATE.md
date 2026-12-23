---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - 'The world scenario measures an edit burst denser than the harness dig''s, apart from the steady figures: the server''s own tool at its cap and eight players building, each checked to have done its share.'
  - The busiest player's rate in that burst is within 500 kbit/s on average over the burst, by both steps of the fix; beside a horde far zombies give way, and only the server's own tool there may reach about 530 (the owner, 2026-12-22).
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
-

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The owner, 2026-12-22 (sheet edit-bursts): fix-plan = both-steps, beside-horde = zombies-yield, how-judged = average, with peaks and repairs reported beside it.
- Step 1 (e90e6cd4, gpc21, loaded host): the busiest player's average in the gathered burst 1342 -> 587 kbit/s, in the spread one 1605 -> 591, limit 500; chunk refetches 4188 and 8023 -> 0 and 0. In a second run on a busier host the spread burst read 730 with 1177 refetches, as the clients' workers fell behind and the pool of 512 waiting edits filled 758 times: the run on the reference machine must watch `edit_pool_full`. Of three runs after the change one stopped before the bursts, a player short of the crowd's gathering, cause unknown.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
