---
created: 2026-12-25
priority: '1'
---

# B-25EIVKTKTAOUSNYC The walk's stamping test takes a round trip that gets shorter for a lost input

## Why
On a loaded host `a_walk_is_stamped_by_the_core_once_for_each_clock_and_a_skipped_stamp_or_a_full_queue_sends_nothing` can fail, and a failure costs a suite run before a merge. Its frames come one tick apart, and it asks that each lets an input go. The schedule rightly sends none while the lead shrinks: when the first round trip was a slow one, the next frame's target is no later than the last, and the walk is skipped until the clock catches up.

## Done-when
- Each later frame of the test is at the tick the last attempt was for, so any lead gives a later target, and no round trip decides the outcome.

## Notes
- `capi/tests/c_api.rs`, the frames after the first attempt, the second attempt and the full one. The rule is `Schedule::claim`'s in `core/src/predict.rs`, whose own test covers the shrinking lead.
- Seen 2026-12-25 on task/bash-cracks-main 212472c64, which changes neither the schedule nor the walk, at a load of about 60. That the lead shrank is read from the code and the outcome, `Skipped` where `Sent` was asked for, not measured. The log: gpc21:/scratch/agent1/mork-lead-1/bash/gate6a-test.log, line 72.
- Worth doing together with B-7YR3YQS5MOCVVG4Q, the other check that a busy host fails.
