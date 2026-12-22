/* The implementations of the sokol headers the client uses, compiled with third-party flags. */
#define SOKOL_IMPL
/* With assertions on sokol holds glGetError() to be clear after each buffer it creates, so a GPU out of memory
   would abort the client there, before the terrain reads the error and tells the player (terrain.c). The
   optimised builds define NDEBUG, which turns that off, but by the compiler's own choice of flags, which a
   build of another kind would not share. */
#define _SG_GL_CHECK_ERROR()
#include "sokol_log.h"
#include "sokol_app.h"
#include "sokol_gfx.h"
#include "sokol_glue.h"
/* sokol_imgui's C implementation calls Dear ImGui through dcimgui's bindings. */
#include "cimgui.h"
#include "sokol_imgui.h"
