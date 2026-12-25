---
created: 2026-12-08
---

# B-MMTFZ3LIG2S426CI An attack wind-up longer than the clip's hit time hits early

## Why
A designer who sets an attack's wind-up longer than its clip's hit time to delay the hit gets the hit at the clip's hit time, before the wind-up ends, with no error at load; the content says one thing and the game does another.

## Notes
An attack wind-up longer than the clip's `hit_at` hits at `hit_at`, before the wind-up ends (`core/src/actors/compose.rs#attack_clip_time`). The comments say so. If the wind-up is meant to hold the hit back, the clip should wait instead.
- Bashing plays it since 2026-12-25: the server deals the hit when the wind-up ends, so a longer `bash.windup_s`, or a model that strikes sooner, shows the hit before it lands (review 93, finding 3). Mended on task/review-93-fixes: the clip waits on its first pose.
