#ifndef MORK_CLIENT_SKY_H
#define MORK_CLIENT_SKY_H

#include <stdint.h>

#include "camera.h"
#include "mork_core.h"

/* The display's gamma: colours are given in sRGB and lit in linear terms, which a colour raised to it
   gives. */
#define SKY_GAMMA 2.2f

/* The sky of a frame (`MorkView::sky`) as the world's shaders take it: one uniform block, set each
   frame, beside each pass's own, so the time of day moves the picture with no other upload. The block
   ends before `dome`, or with the light's trial's haze before `hazed` (haze.h). */
typedef struct SkyUniforms {
    /* The sky's colour, sRGB, which fog fades lit places toward by their sky light short of its last
       stretch, and to the sky's own where sky light reaches over it (`fade`, D-UHPLHWSKSBGO7K5L); and
       sky light's share of the brightest level, from the sky's level unrounded, so the picture is never
       darker than the sim (D-DN5S2O3ILYK6OQWP). */
    float sky[4];
    /* The hue of sky light, of full value, sRGB: laid on the encoded colour last, which a power allows;
       and the sky's floor, the least level sky light is drawn at wherever any reaches, unrounded. */
    float sky_light[4];
    /* The colours the haze takes, DomeUniforms' (dome.h); and the air: how many metres off it begins, 1 over its
       thickness in metres, and its power. The fourth is free. */
    float dome[12];
    float air[4];
    /* Whether the shaders have the haze, and these two are filled in (`haze_put`). */
    bool hazed;
} SkyUniforms;

/* The light curve as `brightness` below takes it: its exponent, a pass's own value and the brightest
   level; the fourth is free. */
typedef struct LightCurve {
    float curve[4];
} LightCurve;

/* The fog as `fade` below takes it: where it starts and where it hides everything, in metres from
   the eye, and the last share of its depth over which its haze turns to the sky's own colour where
   sky light reaches; the fourth is free. view.rs validates both divisors `fade` takes from it: the
   depth, by the start's share of the view distance, and the share. */
typedef struct Fog {
    float fog[4];
} Fog;

#define SKY_TEXT(x) #x
#define SKY_VALUE(x) SKY_TEXT(x)

/* The block's uniforms; the level sky light of `sky_light_level` is drawn at: scaled by the sky's
   level, and no lower than its floor where any reaches, the floor ramping in below level 1 so that a
   blend toward a place no sky light reaches fades to black rather than stepping; how bright a light
   level is drawn under the light curve `curve` (LightCurve):
   its share of the brightest level raised to the curve's exponent, so the dimmest lit level fades to
   level 0, no light at all, black, day or night, by a step no larger than the others; and how fog
   `fog` (Fog) fades what a light level of `level` drew at a place of sky light `sky_light_level`,
   `metres` from the eye: lit, toward the sky's colour as bright as that sky light is drawn under a
   full sky, so that open ground fades to the sky at any hour, the sky's colour carrying the hour,
   and a lit place no sky light reaches fades into the dark around it, not into a haze of the sky
   underground; over the fog's last stretch that haze turns to the sky's own colour where sky light
   reaches, so that where the view ends, terrain the sky only partly reaches melts into the sky rather
   than outlining the edge, the turn ramping in below sky light level 1 so that a place no sky light
   reaches stays dark to the end and meets sky-lit places without a step; unlit, to black, so that no
   light is ever drawn as anything but black. */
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
    "vec3 fade(vec4 curve, vec4 fog, vec3 drawn, float level, float sky_light_level, float metres) {\n"              \
    "  float fogged = clamp((metres - fog.x) / (fog.y - fog.x), 0.0, 1.0);\n"                                         \
    "  float skyward = clamp(1.0 - (1.0 - fogged) / fog.z, 0.0, 1.0) * min(sky_light_level, 1.0);\n"                   \
    "  vec3 haze = sky.rgb * mix(pow(brightness(curve, sky_light_level), 1.0 / GAMMA), 1.0, skyward);\n"              \
    "  return level > 0.0 ? mix(drawn, haze, fogged) : vec3(0.0);\n"                                                  \
    "}\n"

/* The uniforms of `sky` under light levels of at most `max_light`. */
SkyUniforms sky_uniforms(const MorkSky *sky, uint32_t max_light);

/* The light curve of `view`, with `own` in the slot a pass keeps for itself. */
LightCurve light_curve(const MorkViewSettings *view, float own);

/* Ends what `camera` sees at `seen_m`, the view distance in use on the ground, where the fog hides everything, so that
   nothing past it is drawn: returns that fog, which begins at `fog_start_m` and turns to the sky's colour as `view`
   says. */
Fog see_to(const MorkViewSettings *view, uint32_t seen_m, float fog_start_m, Camera *camera);

/* `colour`, sRGB, in linear terms. */
float linear(float colour);

#endif
