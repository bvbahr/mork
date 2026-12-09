---
created: 2026-12-09
---

# B-VMAMZWK57ZSMYZC6 A mod chooses the client's font

## Why
The client's text is drawn in one embedded font (Intel One Mono). A mod that changes the UI's look cannot change its letters, which is part of the UI that D-KLDRXVXUNT5YLWRL makes player-installable.

## Notes
- A TTF in content, read through the core and handed to the client in place of the embedded one, with the glyph set it draws, which the client bakes before the first frame as it bakes its own (client/src/ui_render.c, UI_GLYPHS), and against which the draw heap's floor is measured. From task/readable-font (U-JTTGTG5UFUWOTXUR).
