#ifndef EGL_CONTEXT_H
#define EGL_CONTEXT_H

// A GL context on a hardware GPU with no window or display server, so the client's non-interactive
// runs time the GPU the host has, display or not, and never a software rasteriser. It has no
// surface: every frame draws into a framebuffer of its own. libEGL is loaded at run time, so
// neither building the client nor running it in a window needs it; GL calls reach the context
// through glvnd, whose dispatch follows the current EGL context.

typedef enum EglOpened {
    EGL_OPENED_CONTEXT, // a context is current
    EGL_OPENED_NO_GPU,  // the host has no hardware EGL device
    EGL_OPENED_FAILED,  // a hardware device gave no context, said why on stderr
} EglOpened;

// Makes a GL `major`.`minor` core context current on the first hardware EGL device.
EglOpened egl_open(int major, int minor);
void egl_close(void);

#endif
