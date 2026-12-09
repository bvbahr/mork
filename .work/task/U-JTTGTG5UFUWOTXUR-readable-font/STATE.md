---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - Every text the client draws (the window overlay and the UI) is Intel One Mono, at a size the owner can read; one font and one way of drawing text
  - The font is pinned and fetched the way the repo already brings third-party files in, with its licence shipped beside it, and nothing binary is committed unless a decision allows it
  - CI green on the branch, with the drawn scenarios' shots updated and looked at
  - The owner confirms it reads well in play
---

# task/readable-font

## Purpose
The owner cannot read the client's text: the window's status text is sokol debugtext's 8x8 KC85/3 bitmap font (client/src/window_main.c) and the UI is Dear ImGui's default bitmap font. Owner, 2026-12-09: use Intel One Mono (https://github.com/intel/intel-one-mono, SIL OFL 1.1) instead.

## Scope
In: every text the client draws in Intel One Mono, through Dear ImGui alone (the window's status text and crosshair as well as the UI); the font pinned in client/deps.pin and embedded by the build, its licence beside the binaries and in the bundle; the text size as content (`look.text_px`); the draw heap's floor re-derived for the font and held to it by ui-test. The choices, and what was weighed against them, are in DESIGN.md.
Out: a font a mod chooses (a backlog candidate); the headless client, which draws nothing.

## Context & constraints
- One font and one way of drawing text (the first criterion): sokol debugtext leaves the client.
- Third-party files come through client/deps.pin at a pinned commit and are never committed; generated files neither (D-25NNWIRHCCKJBMSL).
- The windows job cross-builds with zig cc; the font is embedded in the binary, so it needs no runtime path there.
- task/play-in-eyes and task/doll-proportions touch client/src/window_main.c too: the change there is kept to draw_text, draw_crosshair and the frame's order around the text, apart from the camera code.

## Next
CI on the branch: read ui-test's "draw heap at its floor" line and set MIN_UI_DRAW_HEAP_KIB from it with margin; fetch the drawn scenarios' shots and look at them; then the owner's check in play.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: a font a mod chooses: a TTF in content, read through the core and handed to the client, in place of the embedded one
- [ ] learning: Intel One Mono's repository keeps its release fonts in its tree beside 38 MiB of UFO sources, so client/deps.pin names the files it needs and scripts/deps.sh fetches them sparse, without the other blobs
- [ ] perf: the text is ImGui's now: its glyphs are baked once into the atlas and each frame adds a few hundred quads to the UI's draw list, against debugtext's own pass; ImGui's Render moved from the Ui timing into the Draw timing with the text. Not measured on rob1 yet; the gap is that measurement at the milestone's measure

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 designed (DESIGN.md) and implemented: Dear ImGui alone, Intel One Mono V1.5.0 pinned sparse in deps.pin and embedded, 18 px as content, the draw heap's floor split from the script heap's and tested
- 2026-12-09 CI 48204398669 red: the floor test drove clicks at 48 px, where screens outgrow the test window; it now only draws every screen and judges the memory (357 KiB at its partial run)
