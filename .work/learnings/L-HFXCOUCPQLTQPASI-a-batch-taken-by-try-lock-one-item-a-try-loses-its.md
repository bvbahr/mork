---
date: 2026-12-09
read_if:
  - you drive edits from many threads
  - you change the edit desk
  - a consumer takes a batch under a lock its producers wait on
refs:
  - server/src/desk.rs#serve
---

# L-HFXCOUCPQLTQPASI A batch taken by try-lock, one item a try, loses its next try to the producers it woke

## Observation
A consumer that takes a batch by try-lock, one item a try, and wakes its producers between takes loses its next try-lock to the producers it woke, and its batch ends early. The edit desk did this before `Desk::serve`: laying a roof of 4096 voxels took 393 ticks at a cap of 24, about 10 requests a tick. Taking the batch under one try-lock, replying under that hold and waking the producers once after, it takes the 171 ticks the cap allows.

## Why it matters
A batch read off such a consumer measures the wake-ups, not the work: a tick's cost read there is a fraction of a full batch's, and a cap sized on it is sized on the wrong number. Take the batch under one hold and wake once after. The desk now serves its cap from many editor threads (`support::fill` drives it from as many as the content's cap; the roof's laying desk from twice that), so the old advice to drive it from few no longer holds.
