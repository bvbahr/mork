---
date: 2026-12-04
read_if:
  - you integrate sokol, sokol_imgui or Dear ImGui
  - you render a client headless
refs:
  - client/src/ui_window.c
---

# L-NAOHFXKG7EB6FDVD Wiring sokol and Dear ImGui: flush before the pass, expect injected clicks three frames late, and a client without sokol_app feeds ImGui itself

## Observation
- This sokol drops simgui_render: simgui_flush runs before the render pass and simgui_draw inside it.
- sokol_imgui's setup asserts that sokol_app is running. The UI spike's EGL path had no sokol_app, so it built sokol_imgui without it and fed ImGui the input itself; the client runs under sokol_app (Xvfb when headless) and uses simgui_handle_event.
- sokol_app needs gnu17.
- Input injected into ImGui lands three frames later, so scripted shots wait for it.

## Why it matters
Each cost hours to find; the flush order and the three-frame lag hold for the client's scripted shots, and the sokol_app point returns with any path that drops sokol_app.
