#ifndef GL_DIRECT_H
#define GL_DIRECT_H

// The GL entry points the client calls past sokol_gfx: readback, timer queries and the driver's
// limits. sokol_gfx has none of these, and GL is the client's backend on Linux.
#define GL_GLEXT_PROTOTYPES
#include <GL/gl.h>
#include <GL/glext.h>

#endif
