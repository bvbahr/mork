---
created: 2026-12-17
---

# B-SXHALN4DDARU5RS5 Harness gates read the whole of the report lines they judge

## Why
Low findings, grouped (owner, 2026-12-17, ways-of-working review-end): a gate that reads only part of a client report line can pass a report that says less than it claims. Today's client prints correct lines, so nothing passes wrongly yet; the cost is a later client change slipping past the gate.

## Done-when
- `parse_session_actors` reads slots as digits-only u32, as `client/src/report.c` prints them (review 64's nit).

## Notes
refs: tools/harness/src/frame_gates.rs, tools/harness/src/report.rs
- The frame count of the client's `actors: window drawn` line is read and compared since 499d9e39 (task/near-horde-judged).
