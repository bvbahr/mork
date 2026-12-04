---
date: 2026-12-04
read_if:
  - you integrate sokol, sokol_imgui or Dear ImGui
  - you render a client headless
refs:
  - spike/ui/src/imgui_window.c
---

# L-NAOHFXKG7EB6FDVD Wiring sokol and Dear ImGui for a headless client: build sokol_imgui without sokol_app, flush before the pass, and expect injected clicks three frames late

## Observation
- This sokol drops simgui_render: simgui_flush runs before the render pass and simgui_draw inside it.
- sokol_imgui's setup asserts that sokol_app is running, which it never is headless, so it must be built without sokol_app, and the client then feeds ImGui the window's input itself.
- sokol_app needs gnu17.
- Input injected into ImGui lands three frames later, so scripted shots wait for it.

## Why it matters
Each cost hours to find, and the real client hits all of them the day it renders headless or scripts its shots.
