---
created: 2026-12-05
---

# B-JSYFN2YQEJG2PN7A Perf: sky's delta batching and relight reach

## Why
Performance work. Sky's costs are measured and in budget on rob1, but each has a margin or a growth worth revisiting.

## Notes
- Deltas go one datagram per changed top, about 57 bytes each; batching per column would cut a large build's burst (1.4 Mbit/s for a few seconds at an uncapped desk). An owner call on whether builds that large matter yet.
- One edit relights every followed chunk its light reaches: 27 mesh jobs, about 25 ms of worker time on rob1. It grows with the view.
- The scan of every entry for the chunks a column completion touches is in B-53SRRCD4NPSCCU37; the desk cap's margin is in B-5MJ655G37MPYXPNP.
