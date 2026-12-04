#ifndef CHUNK_LIGHT_EGL_H
#define CHUNK_LIGHT_EGL_H

/* A GL core context on a hardware GPU through EGL, with no window or display server, so the
   client's non-interactive runs time the GPU itself: on hosts with no display, and unpaced by a
   compositor where there is one. libEGL is
   loaded at run time: neither building the client nor running it in a window needs it. */

#include <stdbool.h>

typedef enum EglOpen {
    EGL_OPEN_OK,
    /* No hardware device to try: no libEGL, no device enumeration, or only software devices. */
    EGL_OPEN_NO_DEVICE,
    /* Hardware devices exist, and every one failed; stderr says how. */
    EGL_OPEN_FAILED,
} EglOpen;

/* Makes a GL `major`.`minor` core context current on the first hardware EGL device that gives
   one. Only Mesa's software device (llvmpipe) is not hardware. */
EglOpen egl_open(int major, int minor);
void egl_close(void);

#endif
