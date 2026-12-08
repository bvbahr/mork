---
created: 2026-12-08
---

# B-KISFOVBG2CZ3RQO7 A doll walking downhill does not stutter through the airborne hold

## Why
On real terrain a doll walking downhill is off the ground often enough that the airborne hold freezes its gait phase and fades toward the airborne pose many times a second, so its walk stutters. The doll scenario (server/tests/doll.rs) lays a flat floor because the test world dropped the walker off the ground on half its frames.

## Notes
Consider a grace period: support counts as grounded until the doll has been off the ground longer than a step down takes, or a fall speed past a step down. Check it in the second-client shots of slice/avatar (a walker going down a slope) before choosing.
