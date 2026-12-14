---
created: 2026-12-12
---

# B-XVMAIX377EDV64WF interest test reads chunks and columns followed torn

## Why
The interest test can read the new chunk count beside the old column count and fail a correct run.

## Notes
- CI 48914800983 (linux) failed a_chunk_let_go_is_followed_no_longer (since folded as a phase of a_view_distance_walked_in_a_straight_line_stays_within_its_session_and_allocates_nothing in server/tests/interest.rs, the torn wait_for unchanged) with (2, 9) for (2, 18): Stats::followed (server/src/stats.rs) stores chunks_followed then columns_followed as two Relaxed stores, and the test's wait_for settles on chunks == 2 alone, so it can read the new chunk count beside the old column count. Not touched by task/zombie-hunt; the job was re-run. Fix: wait on the whole pair, or publish the pair as one word.
