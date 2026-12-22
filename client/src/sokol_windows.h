#ifndef MORK_CLIENT_SOKOL_WINDOWS_H
#define MORK_CLIENT_SOKOL_WINDOWS_H

/* What the pinned sokol will do on Windows, from its own code (client/vendor/sokol_impl.c), for gl.c to try
   before sokol does: there a lack is told to the player, where sokol stops the process. */

#include <windows.h>

#include <GL/gl.h>
#include <GL/wglext.h>

#include <stddef.h>

struct sapp_desc;

/* The OpenGL functions sg_setup looks up. */
extern const char *const sokol_gl_names[];
extern const size_t sokol_gl_names_count;

/* The driver's calls sokol's search for a pixel format makes; a list of extensions it lacks is nullptr. */
typedef struct SokolWgl {
    PFNWGLGETEXTENSIONSSTRINGEXTPROC extensions_ext;
    PFNWGLGETEXTENSIONSSTRINGARBPROC extensions_arb;
    PFNWGLGETPIXELFORMATATTRIBIVARBPROC format_attributes;
} SokolWgl;

/* The number of the pixel format sokol_app will take on `dc`, whose OpenGL context is current, for the window
   `window` asks for: its own search, run ahead. 0 where sokol would stop the process, for want of a fitting
   format or since the driver failed one of the search's questions, which `failed` then says. Called before
   sokol_app runs, whose state it leaves clear. */
int sokol_pixel_format(const SokolWgl *wgl, HDC dc, const struct sapp_desc *window, bool *failed);

/* The WGL_CONTEXT_FLAGS_ARB sokol_app asks for, which its debug builds add to. */
extern const int sokol_context_flags;

#endif
