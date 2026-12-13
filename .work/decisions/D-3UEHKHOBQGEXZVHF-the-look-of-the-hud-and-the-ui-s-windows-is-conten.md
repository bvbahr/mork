---
status: accepted
importance: structural
date: 2026-12-10
read_if:
  - you add or change a colour, mark or opacity the HUD or a UI window is drawn in
  - you move the HUD or the crosshair to Luau
  - you give UI scripts a way to style their windows
refs:
  - content/local/look.ts
  - core/src/content/ui.rs#UiLookContent
  - client/src/ui_render.c#ui_render_style
  - client/src/screen_text.c#screen_text_crosshair
---

# D-3UEHKHOBQGEXZVHF While the client draws the HUD, the whole look of the HUD and the UI's windows is content, one file the client applies

## Context
The owner (text-backing sheet, 2026-12-09) asked that every look setting of the HUD and the windows come from content, so that a mod can turn the crosshair off or replace it. Part of the look was content already (ui.json's look: the text, the backing, the error), part sat in view.json (the crosshair's colours), and the rest was fixed in the client: whether the crosshair shows and its glyph, the colours of the HUD's lines, and every Dear ImGui style colour but the windows' background. With the host as it is, the look could live in the Luau UI script, which D-KLDRXVXUNT5YLWRL makes the base UI and every UI mod, or in declarative content compiled to JSON (originally Jsonnet, now TypeScript under D-AMIDXHPWYNKEHYTE) that the C client reads through the core.

## Decision
For the host as it is, where the client draws the HUD (the window's own lines and the crosshair) and applies one style to every window, the whole look is values in content: one file, content/local/look.ts, compiled as ui.json's `look` and validated by the core. The client's drawing holds no colour, mark or opacity of its own. A mod changes the look as it changes any content, by an overlay stating only what it changes. The Luau script keeps what D-XWZZ4ZLC54CTEBWR gives it, a tree of nodes, and meets the look only as the host applies it to the windows it draws.

How a HUD written in Luau is styled, whether it reads these values, overrides them or gets an interface of its own, is not decided here: it is decided when the HUD moves to Luau (D-E3M5JKX5GOP42VBN's "until the HUD moves to Luau").

## Why
- The look is values, not behaviour: PILLARS.md's content-holds-values rule puts them in content, where they are typed, bounded and checked once at load, and a bad colour fails the load instead of a frame.
- Today the HUD is drawn by C outside any window, which a script cannot reach (D-E3M5JKX5GOP42VBN, least privilege): putting its look in the script would open a surface to scripts for values that need no code, ahead of the move that would give scripts the HUD.
- One look applied by the host keeps every window, the base's and a mod's, in one style, validated once rather than each frame.
- It keeps D-KLDRXVXUNT5YLWRL as it is: UI behaviour stays Luau the player installs, and a look mod is local content the player installs, never sent by a server.

## Consequences
- While the client draws the HUD, a new look setting is a field of the look and its bounds in the core, not a literal in the client.
- The look names the windows' parts in the game's words (title bar, button, resize grip, resize edge); the mapping to Dear ImGui's colours is the client's.
- The base look restates Dear ImGui's dark style for the parts the client sets, so the base windows look as they did.
- The HUD's move to Luau revisits this decision for the HUD's look.
