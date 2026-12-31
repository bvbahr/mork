#ifndef MORK_CLIENT_WORLD_TARGET_H
#define MORK_CLIENT_WORLD_TARGET_H

#include "daylight.h"
#include "mork_core.h"
#include "sokol_gfx.h"
#include "tone.h"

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
    /* The tone the blit puts over the world, when it has one. */
    bool toned;
    ToneUniforms tone;
    /* Where the blit changes what it draws, a picture of the target's size for the shots of the world as the window
       shows it, and the blit into that; else none. */
    sg_image shown;
    sg_view shown_attachment;
    sg_pipeline shown_blit;
    /* In a check run, the check's light and actor-part colours (light_check.h); else none. */
    sg_image check;
    sg_view check_attachment;
    sg_image check_part;
    sg_view check_part_attachment;
} WorldTarget;

/* The target at the size `view` has the world drawn at, its blit with the tone and the dither of `look`, and with the
   check's target too when `checked`. False, after saying why on stderr, when the GPU refuses the target or its blit. */
bool world_target_init(WorldTarget *target, const MorkViewSettings *view, const DaylightLook *look, bool checked);

/* Begins the world's pass, cleared to `sky`, and the check's target to no surface; the caller ends it. */
void world_target_begin(const WorldTarget *target, sg_color sky);

/* Inside a pass on the window `window_width` by `window_height`: the world, as large as it fits
   with its shape kept, centred, and the viewport given back whole. */
void world_target_blit(const WorldTarget *target, int window_width, int window_height);

/* Outside any pass, once the world's has ended: an image of the target's size with the world as the blit shows it in a
   window of that size, for the shots that are to be without the UI. */
sg_image world_target_shown(const WorldTarget *target);

#endif
