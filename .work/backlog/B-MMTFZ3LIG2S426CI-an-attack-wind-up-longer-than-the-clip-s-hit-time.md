---
created: 2026-12-08
---

# B-MMTFZ3LIG2S426CI An attack wind-up longer than the clip's hit time hits early

## Why
TODO: the need or problem, and who has it.

## Notes
An attack wind-up longer than the clip's `hit_at` hits at `hit_at`, before the wind-up ends (`core/src/actors/compose.rs#attack_clip_time`). The comments say so. If the wind-up is meant to hold the hit back, the clip should wait instead.
