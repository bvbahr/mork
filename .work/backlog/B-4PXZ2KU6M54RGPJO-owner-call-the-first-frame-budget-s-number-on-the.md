---
created: 2026-12-11
---

# B-4PXZ2KU6M54RGPJO Owner call: the first-frame budget's number on the client's own span

## Why
The first-frame budget now judges only the client's own span, the GPU's wake left out (owner, 2026-12-11; D-CBCY4M2MH23FPM7A). That span is 0.10 to 0.11 s on the reference machine against 3 s, so the budget catches only a growth of about 27 times; 0.3 to 0.5 s would guard it. Sokol's making of the window and context on a ready GPU (0.28 to 0.34 s) is now in no budget and only reported, never flagged.

## Notes
Owner's call (budgets): keep 3 s, or set a tighter number; and whether the ready-GPU window span is watched. Asked on the next drive sheet.
The owner ruled on drive-calls/2026-12-11-devtools: the first frame's budget is 0.5 s (first-frame-number = half-second), and sokol's window-and-context span is reported as a figure of its own, not budgeted (sokol-span = figure). What remains is the change: the budget in tools/harness/trials.json's home for it, the figure in the report, and D-CBCY4M2MH23FPM7A's Consequences.
