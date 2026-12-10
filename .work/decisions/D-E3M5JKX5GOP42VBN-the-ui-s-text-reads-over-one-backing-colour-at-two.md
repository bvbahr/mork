---
status: accepted
date: 2026-12-10
read_if:
  - you change how the HUD or UI windows draw text
  - you move the HUD to Luau
refs:
  - client/src/screen_text.c
  - content/local/ui.libsonnet
---

# D-E3M5JKX5GOP42VBN The UI's text reads over one backing colour at two opacities, per line outside windows

## Context
task/text-backing (2026-12-09) gave the UI's text a backing for contrast; the owner judged it in play and kept it as built (text-backing sheet).

## Decision
The UI's text reads over a backing of one colour at two opacities: the windows draw over it as Dear ImGui's window background (94%), and each line of the client's own text (screen_text) over a rectangle of it, a line high and half a character past each end (75%). Per line, not one panel per block. The crosshair mark has no backing. The colour and both opacities are content, in ui.json's look. A Luau window gets the backing through the style, with no node field to change it; a script cannot reach the per-line backing, as text outside a window does not exist for a script (least privilege, D-XWZZ4ZLC54CTEBWR).

## Why
A window hides what is behind it, a line as little of the world as it can. The background draw list draws in call order, so a line backs itself without knowing its block's extent, and the gaps between blocks stay clear. A backed crosshair would hide the block it aims at. Recorded because D-KLDRXVXUNT5YLWRL makes the HUD a Luau screen in time: then a backed line without a window becomes a node kind or a window flag, and screen_text's rectangle is the mechanism to move.

## Consequences
What a modder controls of the backing is ui.json's look alone until the HUD moves to Luau; the rest of the look is content since task/hud-look (D-3UEHKHOBQGEXZVHF).
