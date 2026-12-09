---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'Every line of the window''s own text (screen_text) is drawn over a backing, and the UI''s windows over the same backing colour: one value, the look''s, set once in Dear ImGui''s style'
  - The backing's colour and opacity are content (look.backing_colour, look.backing_opacity_percent in the UI content), validated by the content check
  - Shots before and after show the text over pale sky and over terrain, drawn by CI's Scenarios step, in the scratchpad's U-text-backing folder; the owner judges the look
  - CI's linux and windows jobs pass on task/text-backing
---

# task/text-backing

## Purpose
Give every text the UI draws a translucent dark backing, one way, so it reads where it crosses pale sky and terrain; its colour and opacity are content, beside the UI's other look values.

## Scope
In: a backing behind every line of the window's own text (screen_text), the UI's windows on the same backing, its colour and opacity in the UI content's look.
Out: the crosshair mark (a backing would hide the block it aims at; its contrast is its two colours'); the Luau screens' own layout; a text shadow or outline.

## Context & constraints
- Every text is Dear ImGui's, in Intel One Mono at look.text_px (readable-font). The UI's windows already draw over their background (ImGui's dark default, 94% opaque); the window's own text (screen_text.c) is drawn straight onto the background draw list, with nothing behind it.
- One way: the look's backing is set once, as Dear ImGui's window background (ui_render_configure); each screen_text line draws a rectangle of that colour behind itself, line height tall so the lines of a block meet without overlapping, padded at the sides by ImGui's FramePadding. Per line, not one panel per block: the background draw list draws in call order, so a line can put its backing down before its text without knowing the block's extent, and a ragged block hides less of the world (the shape of Minecraft's debug screen).
- The UI's look is content (D-KLDRXVXUNT5YLWRL, ui.json's look), so the colour and opacity are too: look.backing_colour (sRGB) and look.backing_opacity_percent, 0..=100, in the content check.

### Origin
Promoted from backlog: B-2XNDZRWNFVNZ43OJ The UI's text gets a background for contrast

### Why
The owner (2026-12-09, judging readable-font): the font reads well; the UI's text needs a background behind it for better contrast where it crosses pale sky and terrain.

### Notes
- The text is Dear ImGui's (D-25NNWIRHCCKJBMSL); a translucent dark panel or per-line backing behind the HUD text, one way for every text the UI draws.
- The owner judges the look.


## Next
CI on task/text-backing; fetch its shots into the scratchpad's U-text-backing/after, set beside before; the owner judges the look.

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
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
