---
phase: finalize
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
The owner could not read the client's text. Before this task, the status text and crosshair used sokol debugtext and the UI used Dear ImGui's default font; both now use Intel One Mono through Dear ImGui, and readability in play awaits the owner's judgement. Owner, 2026-12-09: use Intel One Mono (https://github.com/intel/intel-one-mono, SIL OFL 1.1) instead.

## Scope
In: every text the client draws in Intel One Mono, through Dear ImGui alone (the window's status text and crosshair as well as the UI); the font pinned in client/deps.pin and embedded by the build, its licence beside the binaries and in the bundle; the text size as content (`look.text_px`); the draw heap's floor re-derived for the font and held to it by ui-test. The choices, and what was weighed against them, are in DESIGN.md.
Out: a font a mod chooses (a backlog candidate); the headless client, which draws nothing.

## Context & constraints
- One font and one way of drawing text (the first criterion): sokol debugtext leaves the client.
- Third-party files come through client/deps.pin at a pinned commit and are never committed; generated files neither (D-25NNWIRHCCKJBMSL).
- The windows job cross-builds with zig cc; the font is embedded in the binary, so it needs no runtime path there.
- task/play-in-eyes and task/doll-proportions touch client/src/window_main.c too: the change there is kept to draw_text, draw_crosshair and the frame's order around the text, apart from the camera code.

## Next
Awaiting the owner's play on main at the demo commit (shelf demo/client-manual.md, What to judge): whether 18 px Intel One Mono reads, and whether the light text wants a shadow where it crosses pale sky and terrain. Then finalize (the perf line goes to the milestone's measure on the reference machine) and close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- commits ba2857b (the font, through Dear ImGui alone), 1c7dfc2 (clippy doc wording), b69202f (the floor test draws, clicks none), faff603 (the fixed glyph set and the review's fixes)
- CI 48209368737 green on b69202f, linux and windows; ui-test 491 checks (linux), 494 (asan), 0 failed
- draw heap: ui-test bakes the glyph set and draws every base screen, and text from outside the set, at MAX_UI_TEXT_PX (48 px) in a heap of exactly the floor; the atlas does not change after the first frame; the peak is 1363 KiB in CI 48214697718 (linux and asan), so MIN_UI_DRAW_HEAP_KIB is 2048
- shots from CI 48209368737 in /tmp/claude-1001/s/201058435993/scratchpad/U-JTTGTG5UFUWOTXUR-shots/ (window-smoke, crowd, window-ui-shots/*): every text is Intel One Mono, the status lines and the UI windows alike, and reads at 1280x720; light text on the pale sky and terrain has no shadow, and "visit complete" in green on the sky is the faintest
- suite time on CI 48209368737: 130 s for the whole suite; 92 s excluding drawn steps, within CI's 105 s budget. This was not a judged build-host run.
- owner (2026-12-09): the font is good; the text wants a background for contrast (B-2XNDZRWNFVNZ43OJ)

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog: a font a mod chooses: a TTF in content, read through the core and handed to the client, in place of the embedded one, with the glyph set it draws, which the client bakes before the first frame as it bakes its own (client/src/ui_render.c, UI_GLYPHS) and the draw heap's floor is measured against
- [x] learning: Intel One Mono's repository keeps its release fonts in its tree beside 38 MiB of UFO sources, so client/deps.pin names the files it needs and scripts/deps.sh fetches them sparse, without the other blobs
- [x] record: D-25NNWIRHCCKJBMSL's refs gain scripts/embed.sh, which writes the font as a C source into the third-party store for the build
- [x] perf: the text is ImGui's now: its glyphs are baked once into the atlas and each frame adds a few hundred quads to the UI's draw list, against debugtext's own pass; ImGui's Render moved from the Ui timing into the Draw timing with the text. The frame cost is not yet measured. At the milestone measure, run the frame scenario through deploy on the reference machine; the build host judges suite time only.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 designed (DESIGN.md) and implemented: Dear ImGui alone, Intel One Mono V1.5.0 pinned sparse in deps.pin and embedded, 18 px as content, the draw heap's floor split from the script heap's and tested
- 2026-12-09 CI 48204398669 red: the floor test drove clicks at 48 px, where screens outgrow the test window; it now only draws every screen and judges the memory (357 KiB at its partial run)
- 2026-12-09 CI 48209368737 green; shots looked at; the floor kept at 4096
- 2026-12-09 Fable review: the glyph set is fixed and baked before the first frame, so no script grows the atlas; ImGui's own fonts compiled out; ui-test.sh shows the floor's peak on success; deps.sh keeps a checkout until its replacement is whole and takes old whole-repo checkouts; embed.sh writes under a per-process name
- 2026-12-09 CI 48214697718 green: the floor's peak 1363 KiB; MIN_UI_DRAW_HEAP_KIB set to 2048
- 2026-12-09 CI 48217380739 green at 0ef901e: the floor test holds at 2048 KiB (peak 1363, linux and asan); the suite took 124 s of the 120 s it is held to on rob1
- 2026-12-09 merged origin/main (suite-lead-time's third-party store): deps.sh's sparse fetch folded into the store, the pin's paths naming its folder (dep_dir); embed.sh writes its source into the store, keyed by the file's bytes, in place of a checkout's build folder; the font compiled by vendor.sh like the other third-party code
- 2026-12-09 CI 48222942579 (bvbahr/mork) green on the merge at 127352b: the floor's peak 1363 KiB of 2048 (linux and asan); the suite but its drawn steps 93 s of CI's 105 s, the whole suite 134 s (the 120 s budget is the build host's)
- 2026-12-09 Fable review of the merge: embed.sh's entries are folders put by store_put, the file's name in its key; dep_paths is the one reader of a pin's paths (dep_dir, deps.sh); ci.yml's store comment names the embedded sources; D-25NN's ref to embed.sh left to Harvest
- 2026-12-09 CI 48225084545 (bvbahr/mork) green on the review's fixes at 08e75b0: a cold store, intel-one-mono fetched sparse into it; the floor's peak 1363 KiB of 2048; the suite but its drawn steps 91 s of CI's 105 s, the whole suite 130 s
- 2026-12-09 owner judged it good; perf gap noted on B-34HS (the frame cost measured with the frame scenario on the reference machine)
- 2026-12-09 phase execute → finalize
