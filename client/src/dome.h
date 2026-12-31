#ifndef MORK_CLIENT_DOME_H
#define MORK_CLIENT_DOME_H

#include <stdint.h>

#include "daylight.h"

/* The dome: the sky as the light's trial draws it (MORK_LIGHT's `sky`), which goes with the sun and not with the one
   colour content gives the sky (`SkyUniforms::sky`). A colour at the horizon goes over into another higher up, and
   round the sun lies a glow; by night there are stars; and with `clouds` there are clouds over all of it. Its colours
   are encoded, as content's is. dome_render.h draws it; here is what it looks like, apart from the GPU. */

/* What the dome's colour is reckoned from: three vectors, taken as one array. */
constexpr int DOME_VECTORS = 3;
typedef struct DomeUniforms {
    /* The colour at the horizon; and the sun's bearing along the ground, of length 1, its x. */
    float low[4];
    /* The colour from DOME_WHOLE up; and the bearing's z. */
    float upper[4];
    /* The glow's; and how much of it there is right toward the sun at the horizon. */
    float glow[4];
} DomeUniforms;
static_assert(sizeof(DomeUniforms) == DOME_VECTORS * sizeof(float[4]), "the shaders' array is the whole block");

/* The clouds: the way toward the sun, over the horizon or under it; their colour toward it, and how much of the sky
   they take; and their colour away from it, and the height of the look they begin at. */
typedef struct CloudUniforms {
    float sun[4];
    float cloud_light[4];
    float cloud_dark[4];
} CloudUniforms;

typedef struct Dome {
    DomeUniforms uniforms;
    CloudUniforms clouds;
    /* How bright the stars are: 0 until dusk is well on, and whole where the night's look is. */
    float stars;
} Dome;

/* The dome of `state` at `ms_of_day`. */
Dome dome_at(DaylightState state, uint32_t ms_of_day);

/* The height of a look, the y of its way at length 1, from which the dome has its upper colour alone. */
#define DOME_WHOLE 0.7

/* `dome_colour` is the dome's colour, encoded, the way `way` looks, of length 1: its gradient and the glow, without
   clouds and stars, for whatever else is to end in the sky's colour. Under the horizon it is the horizon's. The glow goes
   by the square of the turn between the look's bearing and the sun's, 1 toward it and 0 away, and fades with height.
   Its parts are for what mixes two heights of one bearing: how far up the gradient a height is, the glow at the horizon
   along a way of any length, and the colour of both. */
#define DOME_GLSL                                                                                                      \
    "uniform vec4 dome[3];\n"                                                                                          \
    "float dome_up(float height) {\n"                                                                                  \
    "  return smoothstep(0.0, " SHADE_VALUE(DOME_WHOLE) ", height);\n"                                                 \
    "}\n"                                                                                                              \
    "float dome_glow(vec3 way) {\n"                                                                                    \
    "  float turn = 0.5 + 0.5 * dot(way.xz, vec2(dome[0].w, dome[1].w)) / max(length(way.xz), 1e-4);\n"                \
    "  return dome[2].w * turn * turn;\n"                                                                              \
    "}\n"                                                                                                              \
    "vec3 dome_mixed(float up, float glow) {\n"                                                                        \
    "  return mix(mix(dome[0].rgb, dome[1].rgb, up), dome[2].rgb, glow * (1.0 - up));\n"                               \
    "}\n"                                                                                                              \
    "vec3 dome_colour(vec3 way) {\n"                                                                                   \
    "  return dome_mixed(dome_up(way.y), dome_glow(way));\n"                                                           \
    "}\n"

/* The block as a shader's description has it. */
#define DOME_UNIFORMS                                                                                                  \
    { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = DOME_VECTORS, .glsl_name = "dome" }

/* The clouds lie over a lattice of squares, each cut into two triangles: how thick they are goes straight from corner to
   corner, so their edges are straight too. The lattice comes round again after CLOUD_SIDE squares, more than a look
   reaches. Each texel has the thickness at a square's corner, at the next along x, along y and along both, halved. */
constexpr int CLOUD_SIDE = 64;
typedef uint16_t CloudLattice[CLOUD_SIDE * CLOUD_SIDE][4];
void dome_cloud_lattice(CloudLattice out);

#endif
