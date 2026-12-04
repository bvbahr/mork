#ifndef IMGUI_WINDOW_H
#define IMGUI_WINDOW_H

// ImGui in a sokol_app window: the player's input, and the pointer's shape. sokol_imgui is built
// without sokol_app, as a headless run has none, so the window's side of it is here.

#include "sokol_app.h"

// Passes what the player did in the window to ImGui.
void imgui_window_event(const sapp_event *event);
// Shows the pointer as ImGui wants it, once a frame is laid out.
void imgui_window_cursor(void);

#endif
