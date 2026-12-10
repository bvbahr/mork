---
created: 2026-12-10
---

# B-64ZSMWMD5FLKFPLA On X11 a scroll while the pointer is held repeats the last mouse turn

## Why
sokol's `_sapp_x11_on_genericevent` (pin 53d67d8a and master) neither zeroes dx/dy nor skips raw events without the motion valuators, so a wheel notch or touchpad scroll under pointer lock turns the player again by the last movement (task/mouse-look's review, read in code).

## Notes
Confirm in play first. Then fix upstream and bump the pin, or carry a patch once scripts/deps.sh can carry one.
