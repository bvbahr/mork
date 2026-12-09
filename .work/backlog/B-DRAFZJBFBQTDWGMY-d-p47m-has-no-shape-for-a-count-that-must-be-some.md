---
created: 2026-12-09
priority: '3'
---

# B-DRAFZJBFBQTDWGMY D-P47M has no shape for a count that must be some with no upper bound

## Why
D-P47MGYQK4IQPVQZO has no shape for a count that must be some and has no upper bound: dolls.rs's gaits ("the role map names no gait"; RoleMap deliberately sets no gait-count limit) and share_percent ("share_percent names no bone"; already bounded by PITCH_SHARES_PERCENT, since each share is at least 1 and they total 100) refuse an empty list in words of their own.

## Notes
- From task/count-between. Settle the shape on the decision (a consequence allowing a worded emptiness refusal, or a least-only helper), then apply it; share_percent alone could be counted 1..=PITCH_SHARES_PERCENT without changing what is accepted.
