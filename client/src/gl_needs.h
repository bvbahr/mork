#ifndef MORK_CLIENT_GL_NEEDS_H
#define MORK_CLIENT_GL_NEEDS_H

#include <stddef.h>

/* What the client's window and world need of an OpenGL, apart from GL, so that the judgement is tested without
   one. Windows asks it of the machine before the window opens (gl.c), as sokol_app and sokol_gfx stop the
   process where they cannot make their context or find a function of it. */

/* The context the shaders are written for (#version 430), which is also the one sokol_app asks for. */
constexpr int GL_NEEDS_MAJOR = 4;
constexpr int GL_NEEDS_MINOR = 3;
/* The storage blocks a world shader reads in its vertex and in its fragment stage: GL 4.3 lets an
   implementation offer none in either (tools/harness/tests/checkout/uniforms.rs counts the shaders'). */
constexpr int GL_NEEDS_VERTEX_BLOCKS = 3;
constexpr int GL_NEEDS_FRAGMENT_BLOCKS = 2;
/* One past the highest storage binding a world shader names (terrain.c holds the two together). */
constexpr int GL_NEEDS_BINDINGS = 5;
/* The uniform components a world shader declares outside blocks in its vertex and in its fragment stage, the
   most of any program's; GL 4.3 promises 1,024 of each, fewer than the fragment stages declare
   (tools/harness/tests/checkout/uniforms.rs counts the shaders'). */
constexpr int GL_NEEDS_VERTEX_COMPONENTS = 32;
constexpr int GL_NEEDS_FRAGMENT_COMPONENTS = 1284;

typedef struct GlCaps {
    /* Whether a first context, of any version, could be made at all. */
    bool context;
    /* The WGL extensions sokol_app makes its window's context through. */
    bool arb_pixel_format;
    bool arb_create_context;
    bool arb_create_context_profile;
    /* Whether a pixel format sokol_app would take was found, by its own search. */
    bool pixel_format;
    /* The version of the core context made, or 0 and 0 when none of GL_NEEDS_MAJOR.MINOR could be. */
    int major;
    int minor;
    /* The first function the client or sokol_gfx loads that the driver does not give, or nullptr. */
    const char *missing_function;
    int vertex_blocks;
    int fragment_blocks;
    int bindings;
    int vertex_components;
    int fragment_components;
} GlCaps;

/* Whether `name` is one of the space-separated words of `list`, which may be nullptr. */
bool gl_has_extension(const char *list, const char *name);

/* Room for gl_lacks's text. */
constexpr size_t GL_LACK_BYTES = 160;

/* Whether the world cannot be drawn with `caps`; writes into `why`, cut to `capacity`, the first thing
   lacking. The size of a storage buffer is not judged here: a session is planned to fit it
   (terrain_most_pages). */
bool gl_lacks(const GlCaps *caps, char *why, size_t capacity);

#endif
