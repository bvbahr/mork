---
created: 2026-12-04
---

# B-VT5VQWEWPKRW2DZA Upstream asks to skelly

## Why
skelly is mork's reference engine. Things found while porting from it that skelly itself should change are collected here, to raise with skelly.

## Notes
- skelly's posedActor reads fixed walk/attack/flinch clip keys and throws on skelly-assets v0.16.0's grouped clips (the bogling's move/trudge); it needs the role rule skelly-assets' viewer uses (that clip, or a group's first) when skelly moves to v0.16.0.
