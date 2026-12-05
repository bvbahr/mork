---
created: 2026-12-05
---

# B-JSYFN2YQEJG2PN7A Perf: sky's delta batching, relight reach and the desk cap's margin

## Why
Performance work. Sky's costs are measured and in budget on rob1, but each has a margin or a growth worth revisiting.

## Notes
- Deltas go one datagram per changed top, about 57 bytes each; batching per column would cut a large build's burst (1.4 Mbit/s for a few seconds at an uncapped desk). An owner call on whether builds that large matter yet.
- One edit relights every followed chunk its light reaches: 27 mesh jobs, about 25 ms of worker time on rob1. It grows with the view.
- Finding the chunks a column completion touches scans every entry; fine for today's window, not for a large one.
- The fresh-chunk worst case holds 7.3 of 8 ms at a desk cap of 24; re-measure when generation or the reference host changes.
- The suite rose from 69 s (walk) to 95 s of its 120 s budget with sky's roof scenarios and the slower roof at a cap of 24; find what grew and trim it before the next slice needs room.
