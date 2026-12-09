---
priority: "2"
created: 2026-12-09
---

# B-DKKLK4KZJUO7GTXH The HUD's and windows' look comes from content whole: crosshair shown or not, its shape, the title bar

## Why
The owner (text-backing sheet, 2026-12-09): the crosshair is fine as it is, "but it's important that it's moddable/tunable: some mods want to disable it, whereas others might want a more in-your-face variant. Come to think of it, all of these settings should come from content."

## Notes
Today the crosshair's two colours come from content/local/view.libsonnet and the strip's opacity from content/local/ui.libsonnet, but whether the crosshair shows, its glyph or shape, and the window title bar's colour are fixed in client/src/window_main.c and the ImGui style. Move every look setting of the HUD and windows into content, one file for the look, so a mod can turn the crosshair off or replace it; weigh where they live against D-KLDRXVXUNT5YLWRL (the base UI is a Luau mod) and D-WKXBE4UQWRSC7MZS's split of message and detail.
