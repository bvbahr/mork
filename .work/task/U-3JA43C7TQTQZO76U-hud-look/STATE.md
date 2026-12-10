---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - whether the crosshair shows, its glyph or shape and its colours, the window title bar's colour and the other ImGui style colours the client sets, and the strip's opacity all come from one content file for the look; none is fixed in client C
  - a test proves a content change turns the crosshair off and another changes its shape, read by the client from compiled content
  - 'the base content''s look is unchanged: shots before and after match, linked through dert'
  - where the look lives is weighed against D-KLDRXVXUNT5YLWRL and D-XWZZ4ZLC54CTEBWR and recorded as a decision
  - CI green on the branch
---

# task/hud-look

## Purpose
Every look setting of the HUD and windows comes from content, one file for the look, so a mod can turn the crosshair off or replace it (the owner, text-backing sheet, 2026-12-09)

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-DKKLK4KZJUO7GTXH The HUD's and windows' look comes from content whole: crosshair shown or not, its shape, the title bar

### Why
The owner (text-backing sheet, 2026-12-09): the crosshair is fine as it is, "but it's important that it's moddable/tunable: some mods want to disable it, whereas others might want a more in-your-face variant. Come to think of it, all of these settings should come from content."

### Notes
Today the crosshair's two colours come from content/local/view.libsonnet and the strip's opacity from content/local/ui.libsonnet, but whether the crosshair shows, its glyph or shape, and the window title bar's colour are fixed in client/src/window_main.c and the ImGui style. Move every look setting of the HUD and windows into content, one file for the look, so a mod can turn the crosshair off or replace it; weigh where they live against D-KLDRXVXUNT5YLWRL (the base UI is a Luau mod) and D-WKXBE4UQWRSC7MZS's split of message and detail.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
