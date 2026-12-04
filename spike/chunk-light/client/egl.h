#ifndef CHUNK_LIGHT_EGL_H
#define CHUNK_LIGHT_EGL_H

/* A GL core context on a hardware GPU through EGL, with no window or display server, so the
   client's non-interactive runs time the GPU a host has even where it has no display. libEGL is
   loaded at run time: neither building the client nor running it in a window needs it. */

#include <stdbool.h>

/* Makes a GL `major`.`minor` core context current on the first hardware EGL device that gives
   one; false, saying why on stderr, when none does. */
bool egl_open(int major, int minor);
void egl_close(void);

#endif
