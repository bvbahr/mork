#ifndef MORK_CLIENT_ACTORS_SHADE_H
#define MORK_CLIENT_ACTORS_SHADE_H

/* A trial of rougher beam shadows on actors: how a fragment reads one beam's record (`mork_core_beams_shade`),
   which starts at word `at` of `shades`. `beam_point` is the fragment relative to the camera, in metres. */
#define ACTOR_SHADE_GLSL                                                                                               \
    "const uint SHADE_WORDS = 2u;\n"                                                                                   \
    "uint beam_bone = 0u;\n"                                                                                           \
    /* Way C: a bit a bone. */                                                                                         \
    "float beam_shade(uint at) {\n"                                                                                    \
    "  return float((shades[at + (beam_bone >> 5)] >> (beam_bone & 31u)) & 1u);\n"                                     \
    "}\n"

#endif
