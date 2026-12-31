#ifndef MORK_CLIENT_TONE_H
#define MORK_CLIENT_TONE_H

#include "daylight.h"

/* The tone: the last step of the light's trial (MORK_LIGHT's `tone`), a curve over the finished picture as it is scaled
   to the window (world_target.h), before the HUD is drawn. It works on encoded colour and has more contrast, less colour
   and a tint. All three fade in together over TONE_RISE of brightness from moonlit white up, so that nothing that dark
   is changed: what the night shows is what the light check judged. Above that a place loses at most a twentieth of its
   brightness, and a strong colour up to a fifth of one channel; with `no-darker` no channel loses anything. */
typedef struct ToneUniforms {
    /* Contrast, saturation and the brightness at which the tone begins; the fourth is free. */
    float grade[4];
    /* What the colour is multiplied by, the fourth free. */
    float tint[4];
} ToneUniforms;

/* The tone of `state` where a level of `max_light` at most is drawn by the light curve's `light_exponent`. */
ToneUniforms tone_uniforms(DaylightState state, float light_exponent, uint32_t max_light);

/* What `tone` makes of the encoded colour `of`: the shader's `toned`. */
void toned(const ToneUniforms *tone, bool no_darker, const float of[static 3], float out[static 3]);

#define TONE_TEXT(x) #x
#define TONE_VALUE(x) TONE_TEXT(x)
/* How far above its beginning the tone is whole. */
#define TONE_RISE 0.18
/* A colour's brightness, by its channels. */
#define TONE_RED 0.2126
#define TONE_GREEN 0.7152
#define TONE_BLUE 0.0722

/* `toned` is the tone over an encoded colour. `dithered` is MORK_LIGHT's `dither`: it moves a colour by less than one
   step of 255 either way, by the pixel `at` alone, so that a picture that stands still does not flicker; what would be
   shown black stays black, and nothing else becomes so. */
#define TONE_GLSL                                                                                                      \
    "vec3 toned(vec4 grade, vec4 tint, vec3 c) {\n"                                                                    \
    "  float l = dot(c, vec3(" TONE_VALUE(TONE_RED) ", " TONE_VALUE(TONE_GREEN) ", " TONE_VALUE(TONE_BLUE) "));\n"     \
    "  float whole = smoothstep(grade.z, grade.z + " TONE_VALUE(TONE_RISE) ", l);\n"                                   \
    "  float curved = 1.0 + grade.x * (l * (3.0 - 2.0 * l) - 1.0);\n"                                                  \
    "  vec3 changed = (l + (c - l) * grade.y) * curved * tint.rgb;\n"                                                  \
    "  vec3 shown = clamp(c + (changed - c) * whole, 0.0, 1.0);\n"                                                     \
    "#ifdef TONE_NO_DARKER\n"                                                                                          \
    "  return max(shown, c);\n"                                                                                        \
    "#else\n"                                                                                                          \
    "  return shown;\n"                                                                                                \
    "#endif\n"                                                                                                         \
    "}\n"                                                                                                              \
    "vec3 dithered(vec3 c, vec2 at) {\n"                                                                               \
    "  const float STEP = 1.0 / 255.0;\n"                                                                              \
    "  float noise = fract(52.9829189 * fract(dot(floor(at), vec2(0.06711056, 0.00583715)))) * 2.0 - 1.0;\n"           \
    "  return mix(c, max(c + noise * STEP, STEP), greaterThan(c, vec3(0.5 * STEP)));\n"                                \
    "}\n"

#endif
