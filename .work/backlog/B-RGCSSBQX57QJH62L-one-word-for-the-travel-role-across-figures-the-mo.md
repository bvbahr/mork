---
created: 2026-12-08
---

# B-RGCSSBQX57QJH62L One word for the travel role across figures: the mob's walk role becomes a gait, and the two gait_phase fields say their unit one way

## Why
Two words for the travel role and one field name in two units make a reader check whether the mob's and the doll's playback are the same thing, against PILLARS' one term for one thing.

## Notes
From overarching review 4 (H4), 2026-12-08. A rename only, including the role names in tools/fixtures; weigh the cost of regenerating the fixtures.
- The mob's travel role is walk (core/src/actors/rig.rs, WALK_KEYS); the doll's is a gait (figures.json's gaits).
- gait_phase means two units: the mob's and the doll's state and input each carry one, in different units; name or document the unit one way.
