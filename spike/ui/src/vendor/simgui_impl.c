// sokol_imgui's renderer, compiled as C against dcimgui's bindings. The build has it without
// sokol_app (SOKOL_IMGUI_NO_SOKOL_APP), which a headless run never starts; imgui_window.c gives it
// a window's input.
#include "sokol_gfx.h"
#include "cimgui.h"

#define SOKOL_IMGUI_IMPL
#include "sokol_imgui.h"
