/* The implementations of the sokol headers the client uses, compiled with third-party flags. */
#define SOKOL_IMPL
#include "sokol_log.h"
#include "sokol_app.h"
#include "sokol_gfx.h"
#include "sokol_glue.h"
#include "sokol_debugtext.h"
/* sokol_imgui's C implementation calls Dear ImGui through dcimgui's bindings. */
#include "cimgui.h"
#include "sokol_imgui.h"
