#ifndef MORK_CLIENT_DAYLIGHT_H
#define MORK_CLIENT_DAYLIGHT_H

#include <stddef.h>
#include <stdint.h>

#include "mork_core.h"
#include "sky.h"
#include "sokol_gfx.h"

/* The light's trial: parts of the day's light, each behind a switch of its own, chosen as the client starts by the words
   of MORK_LIGHT and put into the shaders as they are made (`daylight_defines`). A part that is off is in no shader:
   with none on, each stage's source is, past its preprocessor, what it was before the trial.

   The part `shade` shades a surface by the way it faces the sky and the sun or the moon, in place of content's one share
   for each side. Shade is a factor to a surface's own colour and never to its light: the light check judges the light
   alone, and the floor below keeps the shade itself from hiding what the sim lights. Figures it leaves as they are
   without the trial, shaded by content's shares and one sun that stands still, whose darkest side is under that floor:
   by day more of them stand out from what is behind them. The part `figures` shades them as it does all else.

   The part `sky` draws a sky that goes with the sun in place of content's one colour, and `clouds` its clouds (dome.h).
   The part `haze` is the air before all of the world, which ends in that sky (haze.h).

   The part `tone` works on the finished picture as it is scaled to the window (tone.h). */

/* How the day looks: DESIGN.md's three, and the study's own light, which goes below the floor and over the ceiling and
   is there to be compared with. */
typedef enum DaylightState {
    DAYLIGHT_WARM,
    DAYLIGHT_HALFWAY,
    DAYLIGHT_COLD,
    DAYLIGHT_STUDY,
    DAYLIGHT_STATES,
} DaylightState;

typedef struct DaylightLook {
    bool shade;
    /* On figures too, and only with it. */
    bool figures;
    bool sky;
    /* Over the sky, and only with it. */
    bool clouds;
    /* In the sky's colours, and only with it. */
    bool haze;
    /* Half a step of noise in the sky, against bands in steps of 255, and only with it. */
    bool dither;
    /* The tone over the finished picture; and, only with it, that it takes nothing from any channel. */
    bool tone;
    bool no_darker;
    DaylightState state;
    /* The study's shade alone, or its haze alone, with all else as `state` has it: only with the part it is of. */
    bool study_shade;
    bool study_haze;
    /* The haze without its air: only the fog in the last stretch of the view, which ends in the sky as the haze does. */
    bool clear_air;
    /* In a check run, the shade and the direction it is of in place of the light and the surface (`SHADE_PROOF`). */
    bool proof;
    /* Faults a proof must find: every shade a tenth too dark, half the sun, the sun where no sky light is, and the light
       of a small square of the picture a hundredth of a level too low. */
    bool low_shade;
    bool half_sun;
    bool sun_indoors;
    bool low_spot;
} DaylightLook;

/* The look `words` asks for: words parted by commas, or null for none. False, after saying why on stderr, when one is
   unknown. */
bool daylight_parse(DaylightLook *out, const char *words);

/* The state the shade is of, and the haze. */
DaylightState daylight_shade_state(const DaylightLook *look);
DaylightState daylight_haze_state(const DaylightLook *look);

/* The share of full brightness on the screen no shade goes below, whose power SKY_GAMMA is the floor, F. */
#define SHADE_FLOOR_SHOWN 0.75
/* The steps from the floor to a shade of 1, and from none to 1 for the study's, which has no floor. */
#define SHADE_STEPS 56
#define SHADE_STUDY_STEPS 42
/* The most a packed shade holds. */
#define SHADE_MOST 127

/* What the shaders shade by, one block a frame: SHADE_VECTORS vectors of four, taken as one array, of which a stage may
   read a part and no name goes missing. */
constexpr int SHADE_VECTORS = 9;
typedef struct ShadeUniforms {
    /* The light of the sky from above and from below, and of the sun or the moon at its strength. */
    float upper[4];
    float lower[4];
    float beam[4];
    /* The way toward the sun or the moon; and 2 over the brightest level. */
    float toward[4];
    /* Content's share of each side, in the order of a face's number. */
    float sides[8];
    /* The shade of each of the six faces, then of the four slants by the quarter turns they rise toward, as
       `shade_packed` packs it. */
    uint32_t ready[12];
} ShadeUniforms;
static_assert(sizeof(ShadeUniforms) == SHADE_VECTORS * sizeof(float[4]), "the shaders' array is the whole block");

/* How many ready entries there are, and the first of the slants'. */
constexpr int SHADE_READY = 10;
constexpr int SHADE_SLANTS = 6;

/* What the light of `look` shades by at `ms_of_day`, under content's shares `sides` of the six faces and light levels of
   at most `max_light`. */
ShadeUniforms daylight_shade(const DaylightLook *look, uint32_t ms_of_day, const float sides[static 6],
                             uint32_t max_light);

/* The sun at a time of day, by which every part of the trial goes. */
typedef struct DaylightSun {
    /* The way toward it, of length 1, over the horizon or under it; the moon stands opposite. */
    float toward[3];
    /* Its height in degrees over the horizon. */
    float height;
    /* How much of the day's shade there is and not the night's, from 0 to 1, the sky having a share of its own (dome.c);
       and how much of the high sun's look and not the low one's. */
    float day;
    float high;
} DaylightSun;
DaylightSun daylight_sun(uint32_t ms_of_day);

/* The sun's height at `ms_of_day`, in degrees over the horizon. */
float daylight_sun_height(uint32_t ms_of_day);

/* The floor, F. */
float shade_floor(void);
/* The four numbers of a facing's shade: in the open by channel, and without sky; `n` is of length 1. The shader's
   `shade_open` and `shade_shut`. */
void shade_of(const ShadeUniforms *shade, const float n[static 3], float out[static 4]);
/* They packed, seven bits each, as the shaders' `shade_packed` packs them, and unpacked. */
uint32_t shade_packed(const float of[static 4]);
void shade_unpacked(uint32_t packed, float out[static 4]);

#define SHADE_TEXT(x) #x
#define SHADE_VALUE(x) SHADE_TEXT(x)

/* Shade as every stage reckons it. `shade_open` is the shade of a surface facing `n`, of length 1, under the open sky;
   `shade_shut` its shade where no sky light reaches, content's shares by the square of the normal's part along each axis
   and no less than the floor. Between the two it goes by the sky light's level as the sim has it, before the hour, `raw`:
   from half the brightest level up the more of it the more open (`shade_between`). Lamps change nothing of it.

   A stage that hands a shade on whole packs its four numbers into 28 bits, as steps up from the floor of which
   SHADE_STEPS make 1: so neither the floor nor 1 is crossed by rounding, and a facet and a block that look the same way
   are shaded alike, the CPU packing the ready ones by the same rule. */
#define DAYLIGHT_GLSL                                                                                                  \
    "uniform vec4 shade_by[9];\n"                                                                                      \
    "const float SHADE_FLOOR = pow(" SHADE_VALUE(SHADE_FLOOR_SHOWN) ", " SHADE_VALUE(SKY_GAMMA) ");\n"                 \
    "#ifdef SHADE_STUDY\n"                                                                                             \
    "const float SHADE_BASE = 0.0, SHADE_STEPS = " SHADE_VALUE(SHADE_STUDY_STEPS) ".0;\n"                              \
    "#else\n"                                                                                                          \
    "const float SHADE_BASE = SHADE_FLOOR, SHADE_STEPS = " SHADE_VALUE(SHADE_STEPS) ".0;\n"                            \
    "#endif\n"                                                                                                         \
    "vec3 shade_open(vec3 n) {\n"                                                                                      \
    "  return mix(shade_by[1].rgb, shade_by[0].rgb, 0.5 + 0.5 * n.y)\n"                                                \
    "       + shade_by[2].rgb * max(dot(n, shade_by[3].xyz), 0.0);\n"                                                  \
    "}\n"                                                                                                              \
    "float shade_shut(vec3 n) {\n"                                                                                     \
    "  vec3 side = vec3(n.x > 0.0 ? shade_by[4].y : shade_by[4].x, n.y > 0.0 ? shade_by[4].w : shade_by[4].z,\n"       \
    "                   n.z > 0.0 ? shade_by[5].y : shade_by[5].x);\n"                                                 \
    "  return max(dot(n * n, side), SHADE_FLOOR);\n"                                                                   \
    "}\n"                                                                                                              \
    "vec3 shade_between(vec3 open, float shut, float raw) {\n"                                                         \
    "#ifdef SHADE_INDOORS\n"                                                                                           \
    "  return open;\n"                                                                                                 \
    "#else\n"                                                                                                          \
    "  return mix(vec3(shut), open, clamp(raw * shade_by[3].w - 1.0, 0.0, 1.0));\n"                                    \
    "#endif\n"                                                                                                         \
    "}\n"                                                                                                              \
    "uint shade_packed(vec3 n) {\n"                                                                                    \
    "  vec4 steps = (vec4(shade_open(n), shade_shut(n)) - SHADE_BASE) / (1.0 - SHADE_BASE) * SHADE_STEPS;\n"           \
    "  uvec4 s = uvec4(clamp(floor(steps + 0.5), 0.0, " SHADE_VALUE(SHADE_MOST) ".0));\n"                              \
    "  return s.x | s.y << 7 | s.z << 14 | s.w << 21;\n"                                                               \
    "}\n"                                                                                                              \
    "uint shade_ready(uint entry) {\n"                                                                                 \
    "  return floatBitsToUint(shade_by[6u + (entry >> 2)][entry & 3u]);\n"                                             \
    "}\n"                                                                                                              \
    "vec3 shade_unpacked(uint packed_shade, float raw) {\n"                                                            \
    "  vec4 steps = vec4(uvec4(packed_shade, packed_shade >> 7, packed_shade >> 14, packed_shade >> 21) & 127u);\n"    \
    "  vec4 s = SHADE_BASE + (1.0 - SHADE_BASE) * (steps / SHADE_STEPS);\n"                                            \
    "  return shade_between(s.rgb, s.w, raw);\n"                                                                       \
    "}\n"

/* What a vertex stage that shades hands on: a corner's shade; and for a proof one corner's for the whole triangle, with
   the way that corner faces, since a shade mixed between corners is not the shade of a direction mixed between them. */
#define SHADE_OUT                                                                                                      \
    "#ifdef SHADE_PROOF\n"                                                                                             \
    "flat out vec3 v_shade;\n"                                                                                         \
    "flat out vec3 v_turned;\n"                                                                                        \
    "#else\n"                                                                                                          \
    "out vec3 v_shade;\n"                                                                                              \
    "#endif\n"
#define SHADE_IN                                                                                                       \
    "#ifdef SHADE_PROOF\n"                                                                                             \
    "flat in vec3 v_shade;\n"                                                                                          \
    "flat in vec3 v_turned;\n"                                                                                         \
    "#else\n"                                                                                                          \
    "in vec3 v_shade;\n"                                                                                               \
    "#endif\n"

/* The block as a shader's description has it. */
#define SHADE_UNIFORMS                                                                                                 \
    { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = SHADE_VECTORS, .glsl_name = "shade_by" }

/* What a stage's source takes after its version line for the parts of `look` that are on, DAYLIGHT_GLSL and HAZE_GLSL
   with them; empty with none. */
const char *daylight_defines(const DaylightLook *look);

/* `source`, which begins with its version line, with `look`'s definitions after that line, written into `out`,
   `capacity` bytes long. Null, after saying why on stderr, when it does not fit. */
const char *daylight_vertex(char *out, size_t capacity, const DaylightLook *look, const char *source);

#endif
