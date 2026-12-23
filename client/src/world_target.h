#ifndef MORK_CLIENT_WORLD_TARGET_H
#define MORK_CLIENT_WORLD_TARGET_H

#include "sokol_gfx.h"

/* The world is drawn at the resolution content sets into a target of its own, then scaled to the
   window, so its cost does not grow with the screen while the UI drawn over it stays sharp at the
   window's own. GL only for now: the blit's shaders are GLSL. */

/* The formats of the target, which every pipeline that draws the world is made for. */
constexpr sg_pixel_format WORLD_COLOUR_FORMAT = SG_PIXELFORMAT_RGBA8;
constexpr sg_pixel_format WORLD_DEPTH_FORMAT = SG_PIXELFORMAT_DEPTH;

typedef struct WorldTarget {
    int width;
    int height;
    sg_image colour;
    sg_image depth;
    sg_view colour_attachment;
    sg_view depth_attachment;
    sg_view colour_texture;
    sg_sampler sampler;
    sg_pipeline blit;
    /* With the look study's `msaa`, what the world is drawn to at several samples a pixel, and resolved to
       `colour` as its pass ends; else none. */
    sg_image many_colour;
    sg_image many_depth;
    sg_view many_colour_attachment;
    sg_view many_depth_attachment;
    sg_view resolve_attachment;
    /* In a check run, the second colour the world's pipelines write (light_check.h); else none. */
    sg_image check;
    sg_view check_attachment;
} WorldTarget;

/* Whether the graphics backend in use is one the world has shaders for. */
bool world_target_supported(void);

/* With the check's target too when `checked`. False, after saying why on stderr, when the GPU
   refuses the target or its blit. */
bool world_target_init(WorldTarget *target, int width, int height, bool checked);

/* Begins the world's pass, cleared to `sky`, and the check's target to no surface; the caller ends it. */
void world_target_begin(const WorldTarget *target, sg_color sky);

/* Inside a pass on the window `window_width` by `window_height`: the world, as large as it fits
   with its shape kept, centred, and the viewport given back whole. */
void world_target_blit(const WorldTarget *target, int window_width, int window_height);

#endif
