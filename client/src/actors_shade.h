#ifndef MORK_CLIENT_ACTORS_SHADE_H
#define MORK_CLIENT_ACTORS_SHADE_H

/* A trial of rougher beam shadows on actors: how a fragment reads one beam's record (`mork_core_beams_shade`),
   which starts at word `at` of `shades`. `beam_point` is the fragment relative to the camera, in metres. */
#define ACTOR_SHADE_GLSL                                                                                               \
    "const uint SHADE_WORDS = 7u;\n"                                                                                   \
    /* Way B: the line that picks a column, then each of the four columns' height from which it is lit. */              \
    "float beam_shade(uint at) {\n"                                                                                    \
    "  float along = uintBitsToFloat(shades[at]) * beam_point.x + uintBitsToFloat(shades[at + 1u]) * beam_point.z\n"   \
    "                + uintBitsToFloat(shades[at + 2u]);\n"                                                            \
    "  uint column = uint(clamp(along, 0.0, 3.0));\n"                                                                  \
    "  return beam_point.y >= uintBitsToFloat(shades[at + 3u + column]) ? 1.0 : 0.0;\n"                                \
    "}\n"

#endif
