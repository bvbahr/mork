#ifndef SURFACE_H
#define SURFACE_H

// Where the client's frames go: a window through sokol_app, or, headless, an offscreen target
// of the window's size on a hardware GPU through EGL, which no display or compositor paces. The
// client's init, frame and cleanup run alike on either and reach the surface only through these
// calls. The same seam as chunk-light's, with the window's events added: a headless run has no
// player, and its input is injected.

#include <stdbool.h>

#include "sokol_app.h"
#include "sokol_gfx.h"

typedef struct SurfaceDesc {
    int width;
    int height;
    const char *title;
    // Whether a window paces frames to the display.
    bool vsync;
    void (*init)(void);
    void (*frame)(void);
    void (*cleanup)(void);
    // What the player does in the window.
    void (*event)(const sapp_event *event);
} SurfaceDesc;

typedef enum SurfaceHeadless {
    SURFACE_HEADLESS_DONE,
    // There is no hardware GPU to run on; no callback ran.
    SURFACE_NO_GPU,
    // A hardware GPU failed to give the target; no callback ran, and stderr says why.
    SURFACE_GPU_FAILED,
} SurfaceHeadless;

// Runs the callbacks in a window until surface_quit.
void surface_run_window(const SurfaceDesc *desc);
// Runs them headless until surface_quit.
SurfaceHeadless surface_run_headless(const SurfaceDesc *desc);

sg_environment surface_environment(void);
// What a frame's last pass draws into; shot_save reads it back once that pass has ended.
sg_swapchain surface_swapchain(void);
int surface_width(void);
int surface_height(void);
// Pixels per point: the window's, or 1 headless.
float surface_dpi_scale(void);
// Whether frames go to a window rather than an offscreen target.
bool surface_windowed(void);
void surface_quit(void);

#endif
