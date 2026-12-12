---
created: 2026-12-12
---

# B-EGV4763GR2Y7QPSK perf: separate variation in the viewer opening from changes in mesh cost

## Why
The reference machine's time to every chunk meshed moved with mean mesh cost, but overlapping runs do not establish that the lighting changes helped. A noisy opening is a poor baseline for judging mesh work. This is join plus tail, not the join budget; the owner kept the tail report-only.

## Notes
- task/join-split: 17 runs before 8da6eeea and 0218c999 took 5.26–5.54 s versus 5.10–5.36 s in 13 later runs. Walk mesh means were 605–635 versus 582–609 µs.
- In three runs each at 0f3553ba and 544f8ffa the opening took 5.14–5.22 versus 5.454–5.497 s. Opening mesh means rose from 591–600 to 639–642 µs without a change to mesh.rs. Held showed no clear shift.
- join-split first asked for this before a join anchor is pinned. That prerequisite lapsed once the join ended at held (owner, 2026-12-12): the spread is in join plus tail, which the anchor does not judge, and held showed no clear shift. So an anchor may be pinned first; quantify same-commit spread in scenario-world before attributing an anchor difference. Compare mesh_job::bench across the lighting changes with a code-layout control (L-OKVYIDJNZLCOUX5O); B-HKPRXIFXOVUGRAIA covers coarse-level coverage and reducing cost.
