---
created: 2026-12-10
---

# B-NX7QXJ3SLDLTOPVP The no-net-heap-after-fetch test caught 3 MB left on the client once on CI

## Why
server/tests/allocation.rs#a_join_with_a_fetch_leaves_no_net_heap_on_the_client failed on main's CI (run 48548226154 at db722032, linux): the fetched join grew the client's net runtime by 3,060,066 bytes against [-71, 1561, 1539, 1511, 25] from the cache, a payload of 3,625. The same code passed on fix/review-30's CI (48546370913) an hour before and on 0dedbe83. Either the fetch's scratch or its load is sometimes freed after the stage is reached (a thread or a deferred free racing the measurement), which would make a heap count depend on the host's timing, or a real 3 MB hold appears under some ordering. Either is worth knowing: the first is slice/test-shape's kind of bound, the second a leak.

## Notes
- The test settles the group for 100 ms (SETTLED_FOR) before each join and reads the heap the moment the content stage is reached.
- First step: find what is 3 MB on the client's net runtime during a fetched join (the parsed content? a decompression buffer?) and whether its free is on another thread.
