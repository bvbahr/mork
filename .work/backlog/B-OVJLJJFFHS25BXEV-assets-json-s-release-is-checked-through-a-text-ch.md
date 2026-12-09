---
created: 2026-12-09
---

# B-OVJLJJFFHS25BXEV assets.json's release is checked through a text check of its own, as the other texts are

## Why
assets.json's release is checked inline in core/src/assets/validate.rs as "release is empty", where every other text goes through its own validate_<noun> check and words the form it allows (task/count-least, its review's Nit 3). One way per thing.

## Notes
TODO
