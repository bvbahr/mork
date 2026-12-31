#ifndef MORK_CLIENT_LIGHT_CHECK_H
#define MORK_CLIENT_LIGHT_CHECK_H

#include <stdint.h>

#include "daylight.h"
#include "mork_core.h"
#include "sokol_gfx.h"

/* The never-darker check (D-YFHP4XFISQ2KNXGW, D-3X5JCTHQJTKKMLS6). In a check run the world's
   fragment stages also write, to a target of their own, the light each pixel's colour is built from,
   before the shading by facing and occlusion, and the point it shows, and to a third what
   it is on; the actor stage writes each pixel's drawn row and bone there too, so a flashlight is judged where the walk to that
   part's middle is clear and excused where it is blocked. At each viewpoint's shot the client reads
   both back and hands them to the core (`mork_core_check_light`), which judges each pixel against
   the sim's light found afresh and checks the published limb-shade records apart. What it judges is
   the light factor a stage passes on to the colour, not the colour: a stage that darkens a terrain
   pixel, an actor's sky or torch light, or an actor part whose middle is clear fails, whereas
   darkening what is built from that factor after (albedo, facing, occlusion, fog, blit, driver
   colour path) passes, and `darken` proves the readback and judging, not that. Nor is the arithmetic
   of a run that does not check judged: a check run builds its colour from the light factor apart, a
   run that does not check from one fused product with no such factor (LIGHT_CHECK_GLSL), so a fault
   in that run's `lit_surface` alone passes every check. The client reads back; the rule is the
   core's (D-WAITJHUJJGGWCIPM). */

/* The check's two targets: light and camera-relative point, and for actors the drawn row and bone,
   then the mark of what the pixel is on, and natural ground's block and one (all exact for integers up to 2^24). The mark stays apart from
   the light, whose last digits it would cost: under a steep light curve a dim level has no others. */
constexpr sg_pixel_format LIGHT_CHECK_FORMAT = SG_PIXELFORMAT_RGBA32F;
constexpr sg_pixel_format LIGHT_CHECK_PART_FORMAT = SG_PIXELFORMAT_RGBA32F;
static_assert(sizeof(MorkLightSample) == 4 * sizeof(float) + 5 * sizeof(uint32_t),
              "a sample holds light, point, row, bone, mark, ground and place");

/* What a pixel no world surface covers holds: a brightness no light has. */
#define LIGHT_CHECK_NOTHING (-1.0f)

/* How a world pipeline is made: for a check run, writing the check's target as a second colour,
   and its light scaled by `darken`, which is 1 but where a test darkens it on purpose; and under which parts of the
   light's trial. */
typedef struct LightCheckShading {
    bool on;
    float darken;
    DaylightLook look;
} LightCheckShading;

/* Added to a pixel's mark, over every mark there is, where a channel of its shade is under the floor (daylight.h):
   `light_check_judge` counts it and takes it off. A figure's is held to the floor only where the trial shades figures. */
#define LIGHT_CHECK_LOW_SHADE 1024

/* A world fragment stage's light, after SKY_GLSL, whose GAMMA it uses, in three steps a stage takes
   in turn: `lit_surface` gives the encoded colour of a surface of linear colour `albedo`, shaded by
   content's factors `occlusion` and `facing`, in a light of linear brightness `bright`; `lit_hue`
   lays a hue on that encoded colour; `lit_checked` ends it, the point the pixel shows being `seen`, and
   `mark` what it is on: CHECK_FINE or CHECK_COARSE terrain, which the check judges on a side, the
   latter by the brightest of the cells it stands for, CHECK_SLOPE, a slope inside its voxel, CHECK_SLANT
   and 2 more for each quarter turn, a slant's slope, CHECK_TRIM, a building's trim, CHECK_ACTOR, or CHECK_PLANT,
   a tree or a rock, the last five judged at the point as it is.
   A run that does not check takes one power of the surface and its light together and lays the hue
   on it, in terrain's product as it was before the check, so it pays nothing for the check: on the
   reference machine the same product grouped otherwise cost terrain 0.13 ms (task/check, measured).
   A check run (CHECK_LIGHT) takes the light's power apart and keeps the light factor the colour is
   built from, its hue laid on too, whose brightest channel is the light's encoded brightness: the
   same picture, the light darkened by CHECK_DARKEN, and that factor written, in linear terms, with
   the point to the second colour, and the mark to the third, whose first two an actor's stage and trim's fill after. Rounding may carry a full light a hair past 1, which is taken as
   1: lowering a brightness never hides a darker one. */
#define LIGHT_CHECK_TEXT(x) #x
#define LIGHT_CHECK_VALUE(x) LIGHT_CHECK_TEXT(x)
#define LIGHT_CHECK_GLSL                                                                                               \
    /* What a stage marks its pixel with for what it draws, as MorkLightSample says. */                                \
    "const float CHECK_FINE = 0.0;\n"                                                                                  \
    "const float CHECK_COARSE = float(" LIGHT_CHECK_VALUE(MORK_LIGHT_SAMPLE_COARSE) ");\n"                             \
    "const float CHECK_ACTOR = float(" LIGHT_CHECK_VALUE(MORK_LIGHT_SAMPLE_ACTOR) ");\n"                               \
    "const float CHECK_SLOPE = float(" LIGHT_CHECK_VALUE(MORK_LIGHT_SAMPLE_SLOPE) ");\n"                               \
    "const float CHECK_SLANT = float(" LIGHT_CHECK_VALUE(MORK_LIGHT_SAMPLE_SLANT) ");\n"                               \
    "const float CHECK_PLANT = float(" LIGHT_CHECK_VALUE(MORK_LIGHT_SAMPLE_PLANT) ");\n"                               \
    "const float CHECK_TRIM = float(" LIGHT_CHECK_VALUE(MORK_LIGHT_SAMPLE_TRIM) ");\n"                                 \
    "const float CHECK_FACING = float(" LIGHT_CHECK_VALUE(MORK_LIGHT_SAMPLE_FACING) ");\n"                             \
    "const float CHECK_LEANS = float(" LIGHT_CHECK_VALUE(MORK_LIGHT_SAMPLE_LEANS) ");\n"                               \
    "#ifdef SHADE\n"                                                                                                   \
    "#define FACING_SHADE vec3\n"                                                                                      \
    "const float CHECK_LOW_SHADE = float(" LIGHT_CHECK_VALUE(LIGHT_CHECK_LOW_SHADE) ");\n"                             \
    "#else\n"                                                                                                          \
    "#define FACING_SHADE float\n"                                                                                     \
    "#endif\n"                                                                                                         \
    "#ifdef CHECK_LIGHT\n"                                                                                             \
    "layout(location = 1) out vec4 check_light;\n"                                                                     \
    "layout(location = 2) out vec4 check_part;\n"                                                                      \
    "#ifdef SHADE\n"                                                                                                   \
    "vec3 check_shade;\n"                                                                                              \
    "#endif\n"                                                                                                         \
    "#ifdef SHADE_PROOF\n"                                                                                             \
    "vec3 proof_way;\n"                                                                                                \
    "float proof_raw;\n"                                                                                               \
    "#endif\n"                                                                                                         \
    "vec3 light_factor;\n"                                                                                             \
    "vec3 lit_surface(vec3 albedo, float bright, float occlusion, FACING_SHADE facing) {\n"                            \
    "#ifdef SHADE_LOW\n"                                                                                               \
    "  facing *= 0.9;\n"                                                                                               \
    "#endif\n"                                                                                                         \
    "#ifdef SHADE\n"                                                                                                   \
    "  check_shade = facing;\n"                                                                                        \
    "#endif\n"                                                                                                         \
    "  light_factor = vec3(pow(bright, 1.0 / GAMMA) * CHECK_DARKEN);\n"                                                \
    "  return pow(albedo * (occlusion * facing), vec3(1.0 / GAMMA)) * light_factor;\n"                                 \
    "}\n"                                                                                                              \
    "vec3 lit_hue(vec3 lit, vec3 hue) {\n"                                                                             \
    "  light_factor *= hue;\n"                                                                                         \
    "  return lit * hue;\n"                                                                                            \
    "}\n"                                                                                                              \
    "vec3 lit_checked(vec3 lit, vec3 seen, float mark) {\n"                                                            \
    "  float brightest = max(light_factor.r, max(light_factor.g, light_factor.b));\n"                                  \
    "  check_light = vec4(min(pow(brightest, GAMMA), 1.0), seen);\n"                                                   \
    /* The floor itself, mixed between a triangle's corners, comes out some 2e-5 of it lower. A thousandth of it is    \
       under a tenth of a step of 255 on the screen. */                                                                \
    "#ifdef SHADE\n"                                                                                                   \
    "  mark += any(lessThan(check_shade, vec3(SHADE_FLOOR * (1.0 - 1e-3)))) ? CHECK_LOW_SHADE : 0.0;\n"                \
    "#endif\n"                                                                                                         \
    "#ifdef LIGHT_LOW_SPOT\n"                                                                                          \
    "  if (all(lessThan(abs(gl_FragCoord.xy - vec2(640.0, 200.0)), vec2(20.0)))) {\n"                                  \
    "    check_light.x = pow(max(pow(check_light.x, 1.0 / GAMMA) - 0.01 / 15.0, 0.0), GAMMA);\n"                       \
    "  }\n"                                                                                                            \
    "#endif\n"                                                                                                         \
    "  check_part = vec4(0.0, 0.0, mark, 0.0);\n"                                                                      \
    "#ifdef SHADE_PROOF\n"                                                                                             \
    "  check_light = vec4(check_shade, proof_raw);\n"                                                                  \
    "  check_part = vec4(proof_way, mark);\n"                                                                          \
    "#endif\n"                                                                                                         \
    "  return lit;\n"                                                                                                  \
    "}\n"                                                                                                              \
    "#else\n"                                                                                                          \
    "vec3 lit_surface(vec3 albedo, float bright, float occlusion, FACING_SHADE facing) {\n"                            \
    "  return pow(albedo * (bright * occlusion * facing), vec3(1.0 / GAMMA));\n"                                       \
    "}\n"                                                                                                              \
    "vec3 lit_hue(vec3 lit, vec3 hue) {\n"                                                                             \
    "  return lit * hue;\n"                                                                                            \
    "}\n"                                                                                                              \
    "vec3 lit_checked(vec3 lit, vec3 seen, float mark) {\n"                                                            \
    "  return lit;\n"                                                                                                  \
    "}\n"                                                                                                              \
    "#endif\n"

/* The head of a world fragment stage's source as `shading` asks: `head`, which starts with the
   version line and ends with SKY_GLSL, for a check run the definitions LIGHT_CHECK_GLSL reads, then
   LIGHT_CHECK_GLSL, written into `out`, `capacity` bytes long. Null, after saying why on stderr, when
   it does not fit. */
const char *light_check_head(char *out, size_t capacity, const char *head, LightCheckShading shading);

/* The check run's readback: room for every pixel of the world's two check targets and the compacted
   samples handed to the core. */
typedef struct LightCheck {
    float (*light)[4];
    float (*part)[4];
    MorkLightSample *samples;
    uint32_t pixels;
    /* Pixels of the last picture judged with a shade under the floor. */
    uint32_t low_shades;
    /* And a figure's, which are no fault: content's shares shade figures without the part `figures` (daylight.h), and go
       below the floor. */
    uint32_t low_figures;
} LightCheck;

/* Makes room for `pixels`. False, after saying why on stderr, when there is no memory for them. */
bool light_check_init(LightCheck *check, uint32_t pixels);
void light_check_shutdown(LightCheck *check);

/* Reads back `light_image` and `part_image`, the check's targets, `width` by `height`, once the
   world's pass that drew them has ended, and has the core judge the pixels a world surface covers as
   a picture of `frame`, into `out`. False, after saying why on stderr, when the readback or the core
   fails. `look` is what drew it: a proof of the shade has the shade there and not the light, so nothing of it is judged,
   and it is there to be kept (`light_check_dump`). */
bool light_check_judge(LightCheck *check, MorkCore *core, sg_image light_image, sg_image part_image, int width,
                       int height, const MorkLightFrame *frame, const DaylightLook *look, MorkLightCheck *out);

/* What a dump says of its frame before the pixels, each a float. */
typedef struct LightDumpHead {
    float width;
    float height;
    float ms_of_day;
    float max_light;
    /* Content's light curve: a level's share of the brightest, to this, is its light. */
    float exponent;
    /* Content's shares by facing, in `-x, +x, -y, +y, -z, +z` order. */
    float shares[6];
} LightDumpHead;

/* Writes what `light_check_judge` last read back to `path`, for a script to lay beside another build's: `head`, then
   all of the light target and all of the part target, four floats a pixel, from the picture's lowest row up. False,
   after saying why on stderr, when it cannot. */
bool light_check_dump(const LightCheck *check, const char *path, const LightDumpHead *head);

#endif
