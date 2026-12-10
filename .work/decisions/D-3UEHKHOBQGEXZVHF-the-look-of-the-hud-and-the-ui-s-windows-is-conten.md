---
status: accepted
importance: structural
date: 2026-12-10
read_if:
  - you add or change a colour, mark or opacity the HUD or a UI window is drawn in
  - you move the HUD or the crosshair to Luau
  - you give UI scripts a way to style their windows
refs:
  - content/local/look.libsonnet
  - core/src/content/ui.rs#UiLookContent
  - client/src/ui_render.c#set_style
  - client/src/screen_text.c#screen_text_crosshair
---

# D-3UEHKHOBQGEXZVHF The look of the HUD and the UI's windows is content, one file the client applies, not the UI script's

## Context
The owner (text-backing sheet, 2026-12-09) asked that every look setting of the HUD and the windows come from content, so that a mod can turn the crosshair off or replace it. Part of the look was content already (ui.json's look: the text, the backing, the error), part sat in view.json (the crosshair's colours), and the rest was fixed in the client: whether the crosshair shows and its glyph, the colours of the HUD's lines, and every Dear ImGui style colour but the windows' background. The look could live in two places: in the Luau UI script, which D-KLDRXVXUNT5YLWRL makes the base UI and every UI mod, or in Jsonnet content compiled to JSON (D-4YGMDV6C6WHJW46H) that the C client reads through the core.

## Decision
The whole look of the HUD and the UI's windows is values in content: one file, content/local/look.libsonnet, compiled as ui.json's `look` and validated by the core. The client's drawing (the window's own lines, the crosshair, Dear ImGui's style) holds no colour, mark or opacity of its own. A mod changes the look as it changes any content, by an overlay stating only what it changes. The Luau script keeps what D-XWZZ4ZLC54CTEBWR gives it, a tree of nodes, and reaches the look only as the host applies it to the windows it draws.

## Why
- The look is values, not behaviour: PILLARS.md's content-holds-values rule puts them in content, where they are typed, bounded and checked once at load, and a bad colour fails the load instead of a frame.
- The HUD (the window's own lines and the crosshair) is drawn by C outside any window, which a script cannot reach (D-E3M5JKX5GOP42VBN, least privilege): putting its look in the script would open a new surface to scripts before the HUD moves to Luau, for values that need no code.
- A style a script returned each frame would be validated each frame and could differ between screens; one look applied by the host keeps every window, the base's and a mod's, in one style.
- This keeps D-KLDRXVXUNT5YLWRL: UI behaviour stays Luau the player installs, and a look mod is local content the player installs, never sent by a server. When the HUD moves to Luau, the crosshair's values stay in the look and the mechanism that draws them moves.

## Consequences
- A new look setting is a field of the look and its bounds in the core, not a literal in the client.
- The look names Dear ImGui's parts in the game's words (title bar, button, resize grip); the mapping to ImGui's colours is the client's.
- The base look restates Dear ImGui's dark style for the parts the client sets, so the base windows look as they did.
