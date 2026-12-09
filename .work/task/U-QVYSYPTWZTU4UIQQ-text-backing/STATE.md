---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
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
merge

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- criterion 1: 54da9abf: ui_render_configure sets look.window_backing as ImGuiCol_WindowBg; screen_text_begin takes the look and each screen_text_line draws a rectangle of look.line_backing behind itself, line high, half a character past each end; screen_text_mark unchanged (no backing). The after2 shots show every HUD line backed and the windows back at 94%, the HUD lines no longer reading through them (window-ui-shots/changed.png)
- criterion 2: look.backing_colour [15,15,15], look.window_backing_opacity_percent 94 (Dear ImGui's dark default, as before), look.line_backing_opacity_percent 75 in content/local/ui.libsonnet; the content check bounds each to 0..=100 (core content::ui a_backing_s_opacity_is_a_percentage)
- criterion 3: ui-test's imgui_text_frame draws through screen_text_line (screen_text is in build.sh's ui_sources), and test_screen_text_backing checks the windows' background is the window backing, the two backings share the colour, a line's backing is laid down first with 4 vertices exactly the line backing (Dear ImGui adds 4 of fringe at no opacity), and the glyphs follow in the text's colour; capi's a_backing_is_its_colour_then_its_opacity_as_a_fraction checks 100, 75 and 0 percent and the colour-then-opacity order. ui-test green locally (496 checks) and in CI 48295965417
- criterion 4: before from main's CI 48285981621 in /tmp/claude-1001/s/201058435993/scratchpad/U-text-backing/before, after from CI 48295965417 in /tmp/claude-1001/s/201058435993/scratchpad/U-text-backing/after2; pale sky: shots-linux/window-smoke.png, terrain: shots-linux/doll-grounded.png and crowd.png, window: shots-linux/window-ui-shots/changed.png. The owner judges the look
- criterion 5: CI 48423575413 on 7f2d37f4 (merged with main at 1c6b7e21) green, linux (check, test, scenarios) and windows; its shots in /tmp/claude-1001/s/201058435993/scratchpad/U-QVYSYPTWZTU4UIQQ-shots show the backing as the owner approved it (shots-linux/window-smoke.png, shots-linux/window-ui-shots/changed.png). Before the merge: CI 48295965417 on d77cbd4d green
- the owner's look (text-backing sheet, $(dert shelf)/drive-calls/2026-12-09-text-backing.ask.json and its answers, 2026-12-09, played on the demo server with a client built from f4346284): line-strip "right" ("contrast is good"), the strip at 75% kept; windows "right", 94% in the strips' colour kept; title-bar "keep", Dear ImGui's own colour kept; crosshair "visible", left unbacked ("it's okay as is. We'll revisit"). His wish that the crosshair be moddable and every look setting come from content is B-DKKLK4KZJUO7GTXH, not this task's work
- first pass, one opacity: 88df7d4a, CI 48289147164 green; its shots in /tmp/claude-1001/s/201058435993/scratchpad/U-text-backing/after showed the HUD lines reading through a 75% window (shots-linux/window-ui-shots/changed.png), which the review's S1 turned into two opacities

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: The UI's text reads over a backing of one colour at two opacities: the UI's windows draw over it as Dear ImGui's window background (94%), and each line of the window's own text (screen_text) over a rectangle of it, line high, half a character past each end (75%), so a window hides what is behind it and a line as little of the world as it can. Per line, not one panel per block: the background draw list draws in call order, so a line backs itself without knowing its block's extent, and the gaps between blocks stay clear. The crosshair mark is left unbacked, as a backing would hide the block it aims at. The colour and both opacities are content, in ui.json's look (look.backing_colour, look.window_backing_opacity_percent, look.line_backing_opacity_percent). What a modder controls of the backing is ui.json's look alone: its colour and the two opacities, for every window at once and for the client's own lines. A Luau window gets the backing through the style, with no node field to change or drop it, and a script cannot reach the per-line backing at all, as text outside a window does not exist for a script; that is least privilege (D-XWZZ4ZLC54CTEBWR: opened when a screen needs it). Recorded because D-KLDRXVXUNT5YLWRL makes the HUD a Luau screen in time: then a backed line without a window becomes a node kind or a window flag, and screen_text's rectangle is the mechanism to move
- [x] backlog: the crosshair mark has no backing; if it is lost against pale sky or stone, give it an outline or shadow rather than a box (task/text-backing left it out, a box hides the block aimed at). Drop at finalize: the owner judged it visible (2026-12-09), and its look from content (shown or not, its shape) is B-DKKLK4KZJUO7GTXH
- [x] backlog: a window's title bar stays opaque (Dear ImGui's TitleBgActive) above its now look-coloured body; whether the title bar takes the backing too is the owner's look call. Drop at finalize: the owner kept it (2026-12-09), and the title bar's colour from content is B-DKKLK4KZJUO7GTXH
- [x] learning: the client's shots under a viewpoint folder are the offscreen scene alone; the HUD and UI windows are only in the window's own shot (<scenario>.png), which is where text evidence is
- [x] perf: a filled, unrounded rectangle, which Dear ImGui anti-aliases (8 vertices: 4 solid, 4 of fringe at no opacity, as ui-test saw) and one more text measure per screen_text line, about 20 lines a frame, on the background draw list; no draw command is added (same list, same atlas texture), and the windows' background was drawn already. No allocation outside the draw heap: the background list's buffers grow in the pool over the first frames, and ui-test's draw-heap floor test now draws its text frames through screen_text_line, backing included. Not measured, as it is noise beside the frame's draw list. Gap: none

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 CI 48289147164 green; before/after shots in the scratchpad's U-text-backing; awaits the owner's look
- 2026-12-09 the Fable review (no Must): two opacities for one colour, the windows back at 94% (S1); ui-test draws through screen_text_line and asserts the backing (S2); capi's conversion tested (S3); Harvest completed (S4); wording (S5) and nits
- 2026-12-09 CI 48292219807 and 48293729047 failed ui-test's new backing check: a line's rectangle is anti-aliased, 4 solid vertices and 4 of fringe; d77cbd4d reads the backing by colour, laid down first, and the glyphs after it (ui-test green locally)
- 2026-12-09 CI 48295965417 green on d77cbd4d; shots in the scratchpad's U-text-backing/after2; awaits the owner's look
- 2026-12-09 owner (text-backing sheet): the strip, the windows, the title bar and the crosshair right as built; the look from content whole is B-DKKLK4KZJUO7GTXH
- 2026-12-09 merged main (the content block, held content, typed declines): capi/src/settings.rs's imports conflicted, resolved to main's with OPAQUE_UI_BACKING_PERCENT; the backing test loads through ClientUi::load
- 2026-12-10 CI 48423575413 green on the merged branch (7f2d37f4)
- 2026-12-10 merged (6e233692, CI 48423575413); harvest: D-E3M5JKX5GOP42VBN, L-ASAMH6CQWFKNMH57; the crosshair-outline and title-bar backlog lines dropped (owner judged both; B-DKKLK4KZJUO7GTXH); perf line to the closing commit
- 2026-12-10 phase execute → finalize
