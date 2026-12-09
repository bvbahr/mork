---
created: 2026-12-09
priority: '2'
---

# B-VOT7QAKPXBHPKKGN CI's tick-paced rust scenarios bound the counted suite on slow runners

## Why
CI's rust tests step swings 67-78 s with the runner and is bound by the sum of its tests' times over the runner's four threads (about 350 s of tests, most paced by the server's ticks: the view distance walked 40 s, the two roof scenarios 31-33 s, the eight-player scenarios 13-20 s), so on the slowest runners the counted suite still reads about 97-98 s of 105 (task/ci-headroom, CI 48274027087 and 48271304006).

## Notes
- The next suite growth there needs cheaper tick-paced scenarios, or one that cannot fit moved to a named run as D-4DCUEZRCVRYPM5K4 allows.
- a run went over at 107 s, the suite but its drawn steps, with every test passing (48278649135, task/release-text)
