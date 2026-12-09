---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
awaiting: owner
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
Awaiting the owner: judge the backing in the before/after shots (or in play); its colour and opacity are content (look.backing_colour, look.backing_opacity_percent).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- criterion 1: 88df7d4a sets look.backing once as ImGuiCol_WindowBg (ui_render_configure); screen_text_line draws a WindowBg rect, line high, FramePadding.x at the sides, behind each line; the after shots show every HUD line backed and the windows on the same colour
- criterion 2: look.backing_colour [15,15,15] and look.backing_opacity_percent 75 in content/local/ui.libsonnet; the content check bounds the opacity to 0..=100 (core content::ui test the_backing_is_from_clear_to_opaque, run locally and in CI)
- criterion 3: before from main's CI 48285981621 in /tmp/claude-1001/s/201058435993/scratchpad/U-text-backing/before, after from CI 48289147164 in /tmp/claude-1001/s/201058435993/scratchpad/U-text-backing/after; pale sky: shots-linux/window-smoke.png, terrain: shots-linux/doll-grounded.png and crowd.png, window: shots-linux/window-ui-shots/changed.png. At 75% a window lets the HUD lines behind it show faintly (changed.png). The owner judges the look
- criterion 4: CI 48289147164 on 88df7d4a green, linux (check, test, scenarios) and windows

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: the crosshair mark has no backing; if it is lost against pale sky or stone, give it an outline or shadow rather than a box (task/text-backing left it out, a box hides the block aimed at)
- [ ] learning: the client's shots under a viewpoint folder are the offscreen scene alone; the HUD and UI windows are only in the window's own shot (<scenario>.png), which is where text evidence is
- [ ] perf: a filled rectangle and one more text measure per screen_text line (about 20 lines a frame, 4 vertices each) on the background draw list; the windows' background was drawn already. No allocation (the draw heap is fixed); not measured, as it is noise beside the frame's draw list. Gap: none

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 CI 48289147164 green; before/after shots in the scratchpad's U-text-backing; awaits the owner's look
