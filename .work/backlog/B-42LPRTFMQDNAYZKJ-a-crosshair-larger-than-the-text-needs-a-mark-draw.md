---
created: 2026-12-10
---

# B-42LPRTFMQDNAYZKJ A crosshair larger than the text needs a mark drawn by lines or a second baked font size

## Why
The owner once wanted an "in-your-face" crosshair; a crosshair's size is the text's (text_px), as the font is baked at one size, so the look's glyph cannot grow it.

## Notes
From task/hud-look (D-3UEHKHOBQGEXZVHF): client/src/screen_text.c#screen_text_crosshair draws the look's glyph as text. A larger mark needs drawing by lines from the look's values, or a second baked size. The owner has since called the crosshair fine as it is; pick only on their ask.
