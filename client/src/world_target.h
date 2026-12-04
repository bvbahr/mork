#ifndef MORK_CLIENT_WORLD_TARGET_H
#define MORK_CLIENT_WORLD_TARGET_H

#include "sokol_gfx.h"

/* The world is drawn at the resolution content sets into a target of its own, then scaled to the
   window, so its cost does not grow with the screen while the UI drawn over it stays sharp at the
   window's own (B-AZKRGORUVKFAE62N). GL only for now: the blit's shaders are GLSL. */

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
} WorldTarget;

/* Whether the graphics backend in use is one the world has shaders for. */
bool world_target_supported(void);

/* False, after saying why on stderr, when the GPU refuses the target or its blit. */
bool world_target_init(WorldTarget *target, int width, int height);

/* Begins the world's pass, cleared to `sky`; the caller ends it. */
void world_target_begin(const WorldTarget *target, sg_color sky);

/* Inside a pass on the window `window_width` by `window_height`: the world, as large as it fits
   with its shape kept, centred, and the viewport given back whole. */
void world_target_blit(const WorldTarget *target, int window_width, int window_height);

#endif
