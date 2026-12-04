#ifndef SURFACE_H
#define SURFACE_H

// Where the client's frames go: a window through sokol_app, or, headless, a framebuffer of the
// window's size on a hardware GPU through EGL, which sokol_gfx is given as the swapchain's. The
// client's init, frame and cleanup, and the probe, run alike on either and reach the surface only
// through these calls.

#include <stdbool.h>

#include "sokol_gfx.h"

typedef struct SurfaceDesc {
    int width, height;
    const char *title;
    bool vsync; // whether a window paces frames to the display
    void (*init)(void);
    void (*frame)(void);
    void (*cleanup)(void);
} SurfaceDesc;

typedef enum SurfaceRun {
    SURFACE_RAN,
    SURFACE_NO_GPU,      // headless: the host has no hardware GPU; nothing ran
    SURFACE_GPU_FAILED,  // headless: its GPU gave no target, said why on stderr; nothing ran
} SurfaceRun;

// Runs the callbacks in a window until surface_quit or until it is closed, by Escape too.
void surface_run_window(const SurfaceDesc *desc);
// Runs them headless until surface_quit.
SurfaceRun surface_run_headless(const SurfaceDesc *desc);

sg_environment surface_environment(void);
// What a frame's passes draw into; shot_read reads it back once a pass has ended.
sg_swapchain surface_swapchain(void);
int surface_width(void);
int surface_height(void);
void surface_quit(void);

#endif
