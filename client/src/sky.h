#ifndef MORK_CLIENT_SKY_H
#define MORK_CLIENT_SKY_H

#include <stdint.h>

#include "mork_core.h"

/* The display's gamma: colours are given in sRGB and lit in linear terms, which a colour raised to it
   gives. */
#define SKY_GAMMA 2.2f

/* The sky of a frame (`MorkView::sky`) as the world's shaders take it: one uniform block, set each
   frame, beside each pass's own, so the time of day moves the picture with no other upload. */
typedef struct SkyUniforms {
    /* The sky's colour, sRGB, which fog fades lit places toward by their sky light (`fade`,
       D-UHPLHWSKSBGO7K5L); and sky light's share of the brightest level, from the sky's level
       unrounded, so the picture is never darker than the sim (D-DN5S2O3ILYK6OQWP). */
    float sky[4];
    /* The hue of sky light, of full value, sRGB: laid on the encoded colour last, which a power allows;
       and the sky's floor, the least level sky light is drawn at wherever any reaches, unrounded. */
    float sky_light[4];
} SkyUniforms;

/* The light curve as `brightness` below takes it: its exponent, a pass's own value and the brightest
   level; the fourth is free. */
typedef struct LightCurve {
    float curve[4];
} LightCurve;

#define SKY_TEXT(x) #x
#define SKY_VALUE(x) SKY_TEXT(x)

/* The block's uniforms; the level sky light of `sky_light_level` is drawn at: scaled by the sky's
   level, and no lower than its floor where any reaches, the floor ramping in below level 1 so that a
   blend toward a place no sky light reaches fades to black rather than stepping; how bright a light
   level is drawn under the light curve `curve` (LightCurve):
   its share of the brightest level raised to the curve's exponent, so the dimmest lit level fades to
   level 0, no light at all, black, day or night, by a step no larger than the others; and how fog
   fades what a light level of `level` drew at a place of sky light `sky_light_level`: lit, toward
   the sky's colour as bright as that sky light is drawn under a full sky, so that open ground fades
   to the sky at any hour, the sky's colour carrying the hour, and a lit place no sky light reaches
   fades into the dark around it, not into a haze of the sky underground; unlit, to black, so that
   no light is ever drawn as anything but black. */
#define SKY_GLSL                                                                                                       \
    "const float GAMMA = " SKY_VALUE(SKY_GAMMA) ";\n"                                                                  \
    "uniform vec4 sky;\n"                                                                                              \
    "uniform vec4 sky_light;\n"                                                                                        \
    "float sky_lit(float sky_light_level) {\n"                                                                         \
    "  return max(sky_light_level * sky.w, min(sky_light_level, 1.0) * sky_light.w);\n"                               \
    "}\n"                                                                                                              \
    "float brightness(vec4 curve, float level) {\n"                                                                    \
    "  return level > 0.0 ? pow(min(level / curve.z, 1.0), curve.x) : 0.0;\n"                                         \
    "}\n"                                                                                                              \
    "vec3 fade(vec4 curve, vec3 drawn, float level, float sky_light_level, float fogged) {\n"                          \
    "  vec3 haze = sky.rgb * pow(brightness(curve, sky_light_level), 1.0 / GAMMA);\n"                                 \
    "  return level > 0.0 ? mix(drawn, haze, fogged) : vec3(0.0);\n"                                                  \
    "}\n"

/* The uniforms of `sky` under light levels of at most `max_light`. */
SkyUniforms sky_uniforms(const MorkSky *sky, uint32_t max_light);

/* The light curve of `view`, with `own` in the slot a pass keeps for itself. */
LightCurve light_curve(const MorkViewSettings *view, float own);

/* `colour`, sRGB, in linear terms. */
float linear(float colour);

#endif
