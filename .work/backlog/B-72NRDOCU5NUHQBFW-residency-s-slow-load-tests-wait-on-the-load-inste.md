---
created: 2026-12-14
---

# B-72NRDOCU5NUHQBFW Residency's slow-load tests wait on the load instead of sleeping

## Why
Two residency tests make a load slow with a sleep, so a fast machine can finish the load in time and the test then no longer shows the late case it is named for. The walk determinism test already drives its slow case through the waiter hook on `Loads`, so the same hook can make these two exact.

## Done-when
- `a_chunk_is_held_exactly_load_ticks_after_it_is_sent_whatever_the_thread_did` and `tops_are_absent_until_load_ticks_after_send_whatever_the_thread_did` in `server/src/residency.rs` build their slow loads through `Loads::next_waited`, with no sleep, and assert the exact number of overruns.

## Notes
From task walk-test-guards (U-JQ4RKODGH26VHEKL).
