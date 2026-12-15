---
created: 2026-12-10
priority: '1'
---

# B-GNGCRCL62SKUF27Q Keys held when the window loses focus stay held

## Why
No key-up arrives after a focus loss, so a walk key held through alt-tab keeps walking; pointer lock makes alt-tab mid-walk likelier (task/mouse-look's review).

## Notes
The window already hears the focus loss, where it frees the pointer (`SAPP_EVENTTYPE_UNFOCUSED`, client/src/window_main.c#pointer_event, a run for play only); letting go of every walking key there, in every windowed run, is the likely fix (client/src/window_main.c#walk_event, client/src/walk.h#walk_key).
