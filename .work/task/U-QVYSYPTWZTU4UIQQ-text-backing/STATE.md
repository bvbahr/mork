---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
awaiting: owner
created: 2026-12-09
success_criteria:
  - 'Every line of the window''s own text (screen_text) is drawn over a backing, and the UI''s windows over the same colour at their own opacity: both from the look, the windows'' set once in Dear ImGui''s style; the crosshair mark is left unbacked'
  - The backing's colour and its two opacities are content (look.backing_colour, look.window_backing_opacity_percent, look.line_backing_opacity_percent in the UI content), validated by the content check
  - ui-test draws its text frames through screen_text_line and asserts the line's backing in the draw list and the windows' in the style; capi's percent-to-fraction step and the opacity-last order are tested
  - Shots before and after show the text over pale sky and over terrain, drawn by CI's Scenarios step, in the scratchpad's U-text-backing folder; the owner judges the look
  - CI's linux and windows jobs pass on task/text-backing
---

# task/text-backing

## Purpose
Give the UI's text a translucent dark backing, so it reads where it crosses pale sky and terrain: the UI's windows and each line of the window's own text, in one colour; its colour and opacities are content, beside the UI's other look values.

## Scope
In: a backing behind each line of the window's own text (screen_text); the UI's windows on the same colour at their own opacity; the colour and both opacities in the UI content's look.
Out: the crosshair mark (a backing would hide the block it aims at; its contrast is its two colours'); the Luau screens' own layout; a text shadow or outline.

## Context & constraints
- Every text is Dear ImGui's, in Intel One Mono at look.text_px (readable-font). The UI's windows already drew over their background (ImGui's dark default, 15,15,15 at 94%); the window's own text (screen_text.c) was drawn straight onto the background draw list, with nothing behind it.
- One colour, two mechanisms, two opacities: ui_render_configure sets the look's window backing as Dear ImGui's window background; screen_text_begin takes the look's line backing, and each line draws a rectangle of it behind itself, line high so the lines of a block meet without overlapping, reaching half a character's width past each end. A window hides what is behind it (94%); a line hides as little of the world as it can (75%). One opacity for both let the HUD lines read through the windows (the Fable review's S1, CI 48289147164's changed.png).
- Per line, not one panel per block: the background draw list draws in call order, so a line can put its backing down before its text without knowing the block's extent, and a ragged block hides less of the world (the shape of Minecraft's debug screen).
- The UI's look is content (D-KLDRXVXUNT5YLWRL, ui.json's look), so the colour and opacities are too: look.backing_colour (sRGB) and look.window_backing_opacity_percent and look.line_backing_opacity_percent, each 0..=100 in the content check.

### Origin
Promoted from backlog: B-2XNDZRWNFVNZ43OJ The UI's text gets a background for contrast

### Why
The owner (2026-12-09, judging readable-font): the font reads well; the UI's text needs a background behind it for better contrast where it crosses pale sky and terrain.

### Notes
- The text is Dear ImGui's (D-25NNWIRHCCKJBMSL); a translucent dark panel or per-line backing behind the HUD text, one way for every text the UI draws.
- The owner judges the look.


## Next
Awaiting the owner: judge the backing in the before/after shots (or in play); its colour and opacities are content (look.backing_colour, look.window_backing_opacity_percent, look.line_backing_opacity_percent).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- first pass, one opacity: 88df7d4a, CI 48289147164 green; its shots in /tmp/claude-1001/s/201058435993/scratchpad/U-text-backing/after showed the HUD lines reading through a 75% window (shots-linux/window-ui-shots/changed.png), which the review's S1 turned into two opacities
- before: main's CI 48285981621, in /tmp/claude-1001/s/201058435993/scratchpad/U-text-backing/before; pale sky: shots-linux/window-smoke.png, terrain: shots-linux/doll-grounded.png and crowd.png, window: shots-linux/window-ui-shots/changed.png

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: The UI's text reads over a backing of one colour at two opacities: the UI's windows draw over it as Dear ImGui's window background (94%), and each line of the window's own text (screen_text) over a rectangle of it, line high, half a character past each end (75%), so a window hides what is behind it and a line as little of the world as it can. Per line, not one panel per block: the background draw list draws in call order, so a line backs itself without knowing its block's extent, and the gaps between blocks stay clear. The crosshair mark is left unbacked, as a backing would hide the block it aims at. The colour and both opacities are content, in ui.json's look (look.backing_colour, look.window_backing_opacity_percent, look.line_backing_opacity_percent). What a modder controls of the backing is ui.json's look alone: its colour and the two opacities, for every window at once and for the client's own lines. A Luau window gets the backing through the style, with no node field to change or drop it, and a script cannot reach the per-line backing at all, as text outside a window does not exist for a script; that is least privilege (D-XWZZ4ZLC54CTEBWR: opened when a screen needs it). Recorded because D-KLDRXVXUNT5YLWRL makes the HUD a Luau screen in time: then a backed line without a window becomes a node kind or a window flag, and screen_text's rectangle is the mechanism to move
- [ ] backlog: the crosshair mark has no backing; if it is lost against pale sky or stone, give it an outline or shadow rather than a box (task/text-backing left it out, a box hides the block aimed at)
- [ ] backlog: a window's title bar stays opaque (Dear ImGui's TitleBgActive) above its now look-coloured body; whether the title bar takes the backing too is the owner's look call
- [ ] learning: the client's shots under a viewpoint folder are the offscreen scene alone; the HUD and UI windows are only in the window's own shot (<scenario>.png), which is where text evidence is
- [ ] perf: a filled, unrounded rectangle (4 vertices, 6 indices) and one more text measure per screen_text line, about 20 lines a frame, on the background draw list; no draw command is added (same list, same atlas texture), and the windows' background was drawn already. No allocation outside the draw heap: the background list's buffers grow in the pool over the first frames, and ui-test's draw-heap floor test now draws its text frames through screen_text_line, backing included. Not measured, as it is noise beside the frame's draw list. Gap: none

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 CI 48289147164 green; before/after shots in the scratchpad's U-text-backing; awaits the owner's look
- 2026-12-09 the Fable review (no Must): two opacities for one colour, the windows back at 94% (S1); ui-test draws through screen_text_line and asserts the backing (S2); capi's conversion tested (S3); Harvest completed (S4); wording (S5) and nits
