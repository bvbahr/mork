#ifndef MORK_CLIENT_SKY_H
#define MORK_CLIENT_SKY_H

#include <stdint.h>

#include "mork_core.h"

/* The sky of a frame (`MorkView::sky`) as the world's shaders take it: one uniform block, set each
   frame, beside each pass's own, so the time of day moves the picture with no other upload. */
typedef struct SkyUniforms {
    /* The sky's colour, sRGB, which fog fades to; and sky light's share of the brightest level,
       from the sky's level unrounded, so the picture is never darker than the sim (D-DN5S2O3ILYK6OQWP). */
    float sky[4];
    /* The hue of sky light, sRGB, of full value. */
    float sky_light[4];
} SkyUniforms;

/* The block's uniforms, and how bright a light level is drawn under the light curve `curve`
   (falloff, floor, -, brightest level): a level `falloff` times as bright as the one above it, none
   lit darker than `floor`, and level 0, no light at all, black, day or night. */
#define SKY_GLSL                                                                                                       \
    "uniform vec4 sky;\n"                                                                                              \
    "uniform vec4 sky_light;\n"                                                                                        \
    "float brightness(vec4 curve, float level) {\n"                                                                    \
    "  return level > 0.0 ? max(pow(curve.x, curve.w - level), curve.y) : 0.0;\n"                                     \
    "}\n"

/* The uniforms of `sky` under light levels of at most `max_light`. */
SkyUniforms sky_uniforms(const MorkSky *sky, uint32_t max_light);

#endif
