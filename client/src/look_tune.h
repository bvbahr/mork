#ifndef MORK_CLIENT_LOOK_TUNE_H
#define MORK_CLIENT_LOOK_TUNE_H

/* The look study's palettes and amplitudes in one table, `warm-worn` beside `cold-bleak`: each row is a
   vec4 of the shaders' uniform `look_tune`, read there as T_<name>, and MORK_LOOK_TUNE="name=value,..."
   sets any of them for a run, a number as 0.5 and a colour as #aabbcc. */

#include <stddef.h>

typedef enum TuneKind {
    /* A number. */
    NUMBER,
    /* A surface's or a light's colour: given in sRGB, held linear. */
    LINEAR,
    /* A colour of the sky's: given and held encoded. */
    ENCODED,
} TuneKind;

/* clang-format off */
#define LOOK_TUNES_TABLE(X)                                                                                            \
    /* The ground's shape: the lattice's throw, in voxels; the rounds of smoothing and flattening. */                  \
    X(push_side,     NUMBER,  0.9,      0.9)                                                                           \
    X(push_up,       NUMBER,  0.45,     0.45)                                                                          \
    X(smooth,        NUMBER,  4,        4)                                                                             \
    X(flatten,       NUMBER,  8,        8)                                                                             \
    /* What the land wears: over how many facets around its lie is taken, and how much a voxel above them counts       \
       as steepness; how level it must lie to keep its turf, and to be earth, not rock; and how much of the level      \
       ground is bare. */                                                                                              \
    X(land,          NUMBER,  22,       22)                                                                            \
    X(crest,         NUMBER,  0.10,     0.10)                                                                          \
    X(turf_level,    NUMBER,  0.83,     0.84)                                                                          \
    X(earth_level,   NUMBER,  0.735,    0.735)                                                                         \
    X(bare,          NUMBER,  0.36,     0.34)                                                                          \
    /* The surfaces. */                                                                                                \
    X(patch_at,      NUMBER,  21,       21)                                                                            \
    X(turf,          LINEAR,  0x5e5c3e, 0x525a4a)                                                                      \
    X(turf_dry,      LINEAR,  0x7a6f55, 0x6b6f59)                                                                      \
    X(earth,         LINEAR,  0x40382f, 0x393632)                                                                      \
    X(earth_pale,    LINEAR,  0x5f564b, 0x57524b)                                                                      \
    X(rock,          LINEAR,  0x71716c, 0x65696c)                                                                      \
    X(rock_dark,     LINEAR,  0x56544f, 0x4c5053)                                                                      \
    X(dust,          LINEAR,  0x8f826c, 0x7c7f7e)                                                                      \
    X(dry_from,      NUMBER,  0.52,     0.60)                                                                          \
    X(facet_value,   NUMBER,  0.16,     0.15)                                                                          \
    X(far_calm,      NUMBER,  0.75,     0.75)                                                                          \
    X(facet_hue,     NUMBER,  0.045,    0.03)                                                                          \
    X(concrete,      LINEAR,  0x8d8576, 0x7b8083)                                                                      \
    X(brick,         LINEAR,  0x614a40, 0x51474a)                                                                      \
    X(pane,          LINEAR,  0x272c2d, 0x20272c)                                                                      \
    X(frame,         LINEAR,  0x3d3327, 0x34373a)                                                                      \
    X(board,         LINEAR,  0x6a5137, 0x56514a)                                                                      \
    X(boarded,       NUMBER,  0.25,     0.25)                                                                          \
    X(stain,         LINEAR,  0x8d7459, 0x7d8384)                                                                      \
    X(damp,          LINEAR,  0x40352a, 0x2c302f)                                                                      \
    X(streak,        LINEAR,  0x54402f, 0x373b3c)                                                                      \
    X(wall_patch,    NUMBER,  0.12,     0.12)                                                                          \
    X(block_value,   NUMBER,  0.10,     0.10)                                                                          \
    X(block_hue,     NUMBER,  0.03,     0.02)                                                                          \
    X(stained,       NUMBER,  0.07,     0.07)                                                                          \
    X(chipped,       NUMBER,  0.12,     0.12)                                                                          \
    X(damp_tall,     NUMBER,  1.5,      1.7)                                                                           \
    /* The tufts. */                                                                                                   \
    X(tuft_cover,    NUMBER,  0.60,     0.54)                                                                          \
    X(tuft_tall,     NUMBER,  0.36,     0.34)                                                                          \
    X(tuft_wide,     NUMBER,  0.075,    0.07)                                                                          \
    X(tuft_foot,     LINEAR,  0x4f4a2b, 0x3c4338)                                                                      \
    X(tuft_tip,      LINEAR,  0x696343, 0x5c634a)                                                                      \
    X(rubble,        NUMBER,  0.30,     0.30)                                                                          \
    X(stone,         NUMBER,  0.26,     0.26)                                                                          \
    X(tuft_dry,      LINEAR,  0x7b6f50, 0x737259)                                                                      \
    /* The sun: its height and its bearing in degrees, its light, and the sky's from above and below. */               \
    X(sun_high,      NUMBER,  27,       46)                                                                            \
    X(sun_bearing,   NUMBER,  162,      150)                                                                           \
    X(sun,           LINEAR,  0xffd8ae, 0xdfe8f0)                                                                      \
    X(sun_much,      NUMBER,  1.75,     0.80)                                                                          \
    X(sky_up,        LINEAR,  0x9db0cc, 0xd9dfe6)                                                                      \
    X(sky_down,      LINEAR,  0x8b8c90, 0x8a9098)                                                                      \
    X(sky_much,      NUMBER,  0.95,     1.10)                                                                          \
    X(moon,          LINEAR,  0xdfe9ff, 0xdfe9ff)                                                                      \
    X(moon_key,      NUMBER,  1.5,      1.3)                                                                           \
    X(moon_up,       LINEAR,  0xd8dce4, 0xdce4ee)                                                                      \
    X(moon_down,     LINEAR,  0xb0aca8, 0xacb2ba)                                                                      \
    X(moon_much,     NUMBER,  1.9,      2.0)                                                                           \
    X(floor,         NUMBER,  0.26,     0.26)                                                                          \
    X(shadow_soft,   NUMBER,  0.22,     1.6)                                                                           \
    X(shadow_lift,   NUMBER,  0.55,     0.55)                                                                          \
    X(ao_ground,     NUMBER,  0.18,     0.22)                                                                          \
    X(ao_built,      NUMBER,  0.40,     0.45)                                                                          \
    /* A fire's light, and the study's torch by facet. */                                                              \
    X(fire,          LINEAR,  0xffcf96, 0xffd6ac)                                                                      \
    X(fire_much,     NUMBER,  1.45,     1.65)                                                                          \
    X(torch_floor,   NUMBER,  0.30,     0.30)                                                                          \
    X(torch_dark,    NUMBER,  0.45,     0.45)                                                                          \
    X(torch_near,    NUMBER,  0.9,      0.9)                                                                           \
    X(torch_reach,   NUMBER,  9,        9)                                                                             \
    X(cave_reach,    NUMBER,  17,       15)                                                                            \
    /* The haze, and the sky it takes its colour from. */                                                              \
    X(haze_from,     NUMBER,  6,        4)                                                                             \
    X(haze_far,      NUMBER,  120,      74)                                                                            \
    X(haze_power,    NUMBER,  1.25,     1.15)                                                                          \
    X(sky_flat,      NUMBER,  0.05,     0.05)                                                                          \
    X(sky_low,       ENCODED, 0xb2aa9a, 0x9fa7ad)                                                                      \
    X(sky_high,      ENCODED, 0x6d8598, 0x858f98)                                                                      \
    X(glow,          ENCODED, 0xe8c896, 0xc4cacd)                                                                      \
    X(glow_much,     NUMBER,  0.75,     0.35)                                                                          \
    X(disc,          NUMBER,  0.9,      0.0)                                                                           \
    X(night_low,     ENCODED, 0x1a2029, 0x182028)                                                                      \
    X(night_high,    ENCODED, 0x090c14, 0x0a0f16)                                                                      \
    X(moon_glow,     ENCODED, 0x10151d, 0x0c1218)                                                                      \
    X(cloud_light,   ENCODED, 0xe6d2ae, 0xb4bbc0)                                                                      \
    X(cloud_dark,    ENCODED, 0x8b9092, 0x79838c)                                                                      \
    X(night_cloud,   ENCODED, 0x151a22, 0x161c23)                                                                      \
    X(cloud_much,    NUMBER,  0.60,     0.80)                                                                          \
    X(cloud_from,    NUMBER,  0.12,     0.10)                                                                          \
    /* The steepest ground that may be walked, in degrees, which colours the field's facets; 0 for none. */            \
    X(walk,          NUMBER,  0,        0)                                                                             \
    /* The figures, tinted with the world. */                                                                          \
    X(figure_colour, NUMBER,  0.70,     0.50)                                                                          \
    X(figure_tint,   LINEAR,  0xfff4e2, 0xeef6ff)                                                                      \
    X(figure_much,   NUMBER,  0.95,     0.92)                                                                          \
    X(rim,           NUMBER,  0.55,     0.55)                                                                          \
    /* The tone. */                                                                                                    \
    X(bloom,         NUMBER,  0.32,     0.22)                                                                          \
    X(saturation,    NUMBER,  0.80,     0.72)                                                                          \
    X(contrast,      NUMBER,  0.45,     0.46)                                                                          \
    X(tint,          ENCODED, 0xfffaf2, 0xf4faff)                                                                      \
    X(tint_much,     NUMBER,  1.02,     1.02)                                                                          \
    X(vignette,      NUMBER,  0.22,     0.22)
/* clang-format on */

typedef enum LookTune {
#define X(name, kind, warm, cold) TUNE_##name,
    LOOK_TUNES_TABLE(X)
#undef X
    LOOK_TUNES,
} LookTune;

/* The table's values as the shaders take them, a vec4 a row. */
typedef float LookTuneValues[LOOK_TUNES][4];

/* The values of the palette `cold` or not, then `overrides` (MORK_LOOK_TUNE's form, or null) over them. False,
   after saying which on stderr, when it names no row. */
bool look_tune_take(LookTuneValues out, bool cold, const char *overrides);

/* The shaders' names of the rows and the uniform they are read from. */
const char *look_tune_glsl(void);

#endif
