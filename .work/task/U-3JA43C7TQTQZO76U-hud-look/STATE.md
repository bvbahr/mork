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
In: one look file, content/local/look.libsonnet, compiled as ui.json's `look`: the existing look (text, backing, error), the crosshair moved out of view.json and made whole (shown, glyph, colours aimed and unaimed), the colours of the window's own lines and of the visit's end line, the Dear ImGui style colours of every part a script's window draws (text, border, separator, title bar and focused title bar, button states, resize grip states, scrollbar and its grip's states) and the opacity of what cannot be pressed; the core's types and bounds for them, the C API's MorkUiLook, and the client applying them (screen_text, ui_render's set_style, window_main). Two compiled overlay sets, crosshair-off and crosshair-shape, that ui-test and the C API's tests read.
Out: the OS window's title, "mork", which window-play.sh closes the window by; Dear ImGui's sizes, paddings and rounding (not colours, and the owner named colours); moving the HUD to Luau (D-E3M5JKX5GOP42VBN's later step).

## Context & constraints
The base look must not change: the base look file restates Dear ImGui's dark style colours as sRGB bytes that pack to the same 8-bit values ImGui draws with. Content that is out of bounds fails the load naming the field (PILLARS.md). The crosshair is only drawn in play (L-YRNJK3TXR3K7JSKU: a run with --shot or --ticks is a scenario's), so its shots are taken by xwd of a played window under Xvfb, not by --shot.

### Origin
Promoted from backlog: B-DKKLK4KZJUO7GTXH The HUD's and windows' look comes from content whole: crosshair shown or not, its shape, the title bar

### Why
The owner (text-backing sheet, 2026-12-09): the crosshair is fine as it is, "but it's important that it's moddable/tunable: some mods want to disable it, whereas others might want a more in-your-face variant. Come to think of it, all of these settings should come from content."

### Notes
Today the crosshair's two colours come from content/local/view.libsonnet and the strip's opacity from content/local/ui.libsonnet, but whether the crosshair shows, its glyph or shape, and the window title bar's colour are fixed in client/src/window_main.c and the ImGui style. Move every look setting of the HUD and windows into content, one file for the look, so a mod can turn the crosshair off or replace it; weigh where they live against D-KLDRXVXUNT5YLWRL (the base UI is a Luau mod) and D-WKXBE4UQWRSC7MZS's split of message and detail.


## Next
The lead: review, CI on the branch (the last criterion), merge; the owner judges the look only if a shot below shows a change (none is meant).

## Evidence
- One look file: content/local/look.libsonnet, compiled as ui.json's `look` (content/local/ui.libsonnet imports it; view.json no longer holds the crosshair). Its types and bounds: core/src/content/ui.rs#UiLookContent, #CrosshairContent, #WindowColoursContent; handed to C as capi/src/settings.rs#MorkUiLook. The client's drawing holds no look literal any more: client/src/ui_render.c#set_style sets every Dear ImGui style colour the windows draw with and the disabled opacity from it; client/src/screen_text.c takes the lines' colour and the crosshair (shown, glyph, colours) from it; client/src/window_main.c#draw_text takes the visit's end colours from it. The OS window's title "mork" stays a literal (window-play.sh closes the window by it; not a look setting).
- Decision: D-3UEHKHOBQGEXZVHF (structural) weighs the look's place against D-KLDRXVXUNT5YLWRL and D-XWZZ4ZLC54CTEBWR: values in content the host applies, the UI's behaviour still Luau; no cornerstone changes.
- A content change turns the crosshair off and another changes its shape, read from compiled content: the sets content/sets/crosshair-off.jsonnet and crosshair-shape.jsonnet (overlays of the test set stating only the change). ui-test loads each through mork_core_load_ui and draws the crosshair with the client's screen_text_crosshair (client/src/ui_test_main.c#test_crosshair): the base draws "+" as one quad in its colour aimed and unaimed, the shape mod "[+]" as three quads in its own colours, the off mod nothing; `ui-test: 520 checks, 0 failed, 23 cases`. capi/src/settings.rs#a_mod_turns_the_crosshair_off_or_changes_its_shape_in_the_look holds the same at the C API; core/src/content/ui.rs's tests hold every opacity of the look to a percentage and the glyph to a short mark that draws something.
- The base look is unchanged, shots before (main at 37d1d293) and after (this branch), same scenarios: <http://10.11.1.15:8765/_/s/yme7t3nb6x> (before/, after/, diff/ with differing pixels in magenta, compare.txt <http://10.11.1.15:8765/_/s/ef4xegpzt5>). The crosshair, drawn only in play, is taken by xwd of a played window under Xvfb (crosshair-shot.sh in the folder above's parent): its 64x64 crop at the middle differs in 0 pixels. The window UI shots (title bars focused and not, buttons, borders, backing; window-ui.sh's --ui-shots) and the HUD shots (window-smoke, window-ui-trusted, window-ui-forget) differ only in text that differs between any two runs: the port, the server's key, byte and tick counts, the build id and the scratch path. In play under the mods: <http://10.11.1.15:8765/_/s/ebhv7b3beo> (middles-base-off-shape.png: the base "+", none, the cyan "[+]").
- `mise run check`: `check took 49 s of its 60 s budget`, ok; again at the commit hook, `check took 39 s of its 60 s budget`.
- `mise run test` at 03ceece0, four runs on a host at load 11 to 28 on 8 cores (other coders' suites): each failed only in mork-server's world tests that time ticks under in-process clients (L-2F3F3OPZ7SQ2PKS6), 3 or 4 of 585 per run, e.g. `Summary [ 49.797s] 585 tests run: 582 passed (8 slow), 3 failed, 2 skipped` with `the sim waited for loads the threads had not finished` in eight_players_opening_their_view_distances_at_once_keep_the_tick_rate, eight_walking_players_hold_the_tick_budget_and_the_steady_rate and a_join_among_seven_idle_players_misses_no_tick (other runs added the_client_view_distance_walked_in_a_straight_line_holds_the_budgets, a_tick_full_of_edits_to_fresh_chunks_holds_the_budget and roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again). This unit touches nothing the server reads (ui.json is the client's). Run alone, `-j 1`: `5 tests run: 5 passed`. The steps after the Rust tests, which the suite stops before, run one by one: rust doc tests, client linux and asan (`ok: abrupt ends`), unit linux and asan (`unit-test: 28 checks, 0 failed`), ui analyze (`ui-analyze: the mods check, and 4 scripts are rejected`), ui linux (`ui-test: 520 checks, 0 failed, 23 cases`) and asan (`ui-test: 523 checks, 0 failed, 23 cases`), window smoke, ui and play (each its `ok:` line), all status 0. CI on the branch is the lead's.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: D-E3M5JKX5GOP42VBN's Consequences say the rest of the look moving into content is B-DKKLK4KZJUO7GTXH; with this unit merged it is D-3UEHKHOBQGEXZVHF, and the lead edits the record on main to say so (and drops B-DKKLK4KZJUO7GTXH, which this unit consumed)
- [ ] backlog: B-ZFTDS2W7A3CP5U4E (the owner once preferred a dot to the plus) is now one line of content/local/look.libsonnet; the owner since called the crosshair fine as it is, so the lead may drop it or put it on a sheet
- [ ] learning: the crosshair is drawn only in play, so no --shot or --ui-shots shot shows it; a played window under Xvfb captured with xwd does (the scratch crosshair-shot.sh and xwd2png.py under the unit's evidence folder); a candidate for scripts/ if crosshair shots are wanted again
- [ ] backlog: a crosshair's size is the text's (text_px), as the font is baked at one size; a larger "in-your-face" crosshair than a longer glyph needs a mechanism that draws a mark by lines or bakes a second size
- [ ] perf: the look adds no work per frame: the style is set once where the font is configured, and the crosshair and lines draw as before with their values read from the look instead of literals. Two small overlay sets (crosshair-off, crosshair-shape, of the test set) join every content compile; the suite's whole content compile stayed at `content and actor fixtures: 1 s`. No gap left.
- [ ] backlog: mork-server's world tests that assert "the sim waited for loads the threads had not finished" fail 3 or 4 a run under the shared host's load (11 to 28 on 8 cores), so a local suite cannot pass while other coders run theirs; they pass alone

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 the look whole in content/local/look.libsonnet; D-3UEHKHOBQGEXZVHF recorded; shots before and after match but for per-run text
