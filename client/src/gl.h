#ifndef MORK_CLIENT_GL_H
#define MORK_CLIENT_GL_H

/* OpenGL for the client's own calls, past what sokol_gfx wraps: the timer queries, the readbacks and the
   limits. Windows's opengl32 exports OpenGL 1.1 alone, so what is newer is asked of the driver by name
   (gl_load), for the calls listed here; a call not listed does not compile there. */

#ifdef _WIN32

#include <windows.h>

#include <GL/gl.h>
#include <GL/glext.h>

#include <stddef.h>

#include "gl_needs.h"

#define GL_LOADED(X) \
    X(PFNGLBINDFRAMEBUFFERPROC, glBindFramebuffer) \
    X(PFNGLCHECKFRAMEBUFFERSTATUSPROC, glCheckFramebufferStatus) \
    X(PFNGLDELETEFRAMEBUFFERSPROC, glDeleteFramebuffers) \
    X(PFNGLDELETEQUERIESPROC, glDeleteQueries) \
    X(PFNGLFRAMEBUFFERTEXTURE2DPROC, glFramebufferTexture2D) \
    X(PFNGLGENFRAMEBUFFERSPROC, glGenFramebuffers) \
    X(PFNGLGENQUERIESPROC, glGenQueries) \
    X(PFNGLGETINTEGER64VPROC, glGetInteger64v) \
    X(PFNGLGETQUERYOBJECTIVPROC, glGetQueryObjectiv) \
    X(PFNGLGETQUERYOBJECTUI64VPROC, glGetQueryObjectui64v) \
    X(PFNGLQUERYCOUNTERPROC, glQueryCounter)

#define GL_DECLARE(type, name) extern type name;
GL_LOADED(GL_DECLARE)
#undef GL_DECLARE

struct sapp_desc;

/* What this machine's OpenGL offers the world in the window `wanted` asks sokol_app for, asked through a
   hidden one before it opens. All zero when it gives no context to ask. Writes into `adapter`, cut to `capacity`, the adapter
   asked (gpu_describe), and leaves it as it is when there is none. */
GlCaps gl_probe(const struct sapp_desc *wanted, char *adapter, size_t capacity);

#else

#define GL_GLEXT_PROTOTYPES
#include <GL/gl.h>

#endif

/* Makes the calls above usable, with the client's context current. False, after saying which call the driver
   does not give, when one is missing; elsewhere than on Windows they are linked, and it is true. */
bool gl_load(void);

#endif
