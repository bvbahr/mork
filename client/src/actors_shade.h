#ifndef MORK_CLIENT_ACTORS_SHADE_H
#define MORK_CLIENT_ACTORS_SHADE_H

/* A trial of rougher beam shadows on actors: how a fragment reads one beam's record (`mork_core_beams_shade`),
   which starts at word `at` of `shades`. `beam_point` is the fragment relative to the camera, in metres. */
#define ACTOR_SHADE_GLSL                                                                                               \
    "const uint SHADE_WORDS = 1u;\n"                                                                                   \
    "float beam_shade(uint at) {\n"                                                                                    \
    /* Way A: the height from which the body is lit. */                                                               \
    "  return beam_point.y >= uintBitsToFloat(shades[at]) ? 1.0 : 0.0;\n"                                              \
    "}\n"

#endif
