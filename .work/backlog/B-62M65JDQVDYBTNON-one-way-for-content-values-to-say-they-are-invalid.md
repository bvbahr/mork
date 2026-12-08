---
created: 2026-12-08
---

# B-62M65JDQVDYBTNON One way for content values to say they are invalid: validate, not fault

## Why
Content values say whether they are valid in two shapes: validate() returning Result across content, and fault() returning Option on MorkBlockTable (core/src/world/block.rs). capi/src/state.rs mixes both in one condition, and slice/content adds a second fault(). One way of doing one thing is a pillar; validate wins by count and composes with ?.

## Notes
From the overarching review of 2026-12-08 (part 3). After slice/content merges, turn every fault() into validate().
