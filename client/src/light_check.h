#ifndef MORK_CLIENT_LIGHT_CHECK_H
#define MORK_CLIENT_LIGHT_CHECK_H

#include <stdint.h>

#include "mork_core.h"
#include "sokol_gfx.h"

/* The never-darker check (slice/night DESIGN part 5). In a check run the world's fragment stages also
   write, to a target of their own, the light each pixel's colour is built from, before the shading by
   facing and occlusion, and the point it shows; at each viewpoint's shot the client reads that back
   and hands it to the core, which judges it against the sim's light there (`mork_core_check_light`).
   What it judges is the light factor a stage passes on to the colour, not the colour: a stage that
   darkens the light before that fails, but one darkening what is built from it after (the albedo,
   the shading by facing and occlusion, the fog, the blit, the driver's colour path) passes, and the
   darkening on purpose (`darken`) proves the readback and the judging, not that. Nor is the arithmetic
   of a run that does not check judged: a check run builds its colour from the light factor apart, a
   run that does not check from one fused product with no such factor (LIGHT_CHECK_GLSL), so a fault
   in that run's `lit_surface` alone passes every check. The client reads back; the rule is the core's
   (D-WAITJHUJJGGWCIPM). */

/* A pixel of the check's target as MorkLightSample lays it out: the light's brightest channel in
   linear terms, then the point relative to the camera, in metres. */
constexpr sg_pixel_format LIGHT_CHECK_FORMAT = SG_PIXELFORMAT_RGBA32F;
static_assert(sizeof(MorkLightSample) == 4 * sizeof(float), "a check pixel is a sample");

/* What a pixel no world surface covers holds: a brightness no light has. */
#define LIGHT_CHECK_NOTHING (-1.0f)

/* How a world pipeline is made: for a check run, writing the check's target as a second colour,
   and its light scaled by `darken`, which is 1 but where a test darkens it on purpose. */
typedef struct LightCheckShading {
    bool on;
    float darken;
} LightCheckShading;

/* A world fragment stage's light, after SKY_GLSL, whose GAMMA it uses, in three steps a stage takes
   in turn: `lit_surface` gives the encoded colour of a surface of linear colour `albedo`, shaded by
   content's factors `occlusion` and `facing`, in a light of linear brightness `bright`; `lit_hue`
   lays a hue on that encoded colour; `lit_checked` ends it, the point the pixel shows being `seen`, and
   `mark` what it is on: CHECK_FINE or CHECK_COARSE terrain, which the check judges on a side, the
   latter by the brightest of the cells it stands for, or CHECK_ACTOR, judged at the point as it is.
   A run that does not check takes one power of the surface and its light together and lays the hue
   on it, in terrain's product as it was before the check, so it pays nothing for the check: on the
   reference machine the same product grouped otherwise cost terrain 0.13 ms (task/check, measured).
   A check run (CHECK_LIGHT) takes the light's power apart and keeps the light factor the colour is
   built from, its hue laid on too, whose brightest channel is the light's encoded brightness: the
   same picture, the light darkened by CHECK_DARKEN, and that factor written, in linear terms, with
   the point to the second colour. Rounding may carry a full light a hair past 1, which is taken as
   1: lowering a brightness never hides a darker one. */
#define LIGHT_CHECK_TEXT(x) #x
#define LIGHT_CHECK_VALUE(x) LIGHT_CHECK_TEXT(x)
#define LIGHT_CHECK_GLSL                                                                                               \
    /* What a stage adds to its pixel's brightness for what it draws, as MorkLightSample says. */                     \
    "const float CHECK_FINE = 0.0;\n"                                                                                  \
    "const float CHECK_COARSE = float(" LIGHT_CHECK_VALUE(MORK_LIGHT_SAMPLE_COARSE) ");\n"                             \
    "const float CHECK_ACTOR = float(" LIGHT_CHECK_VALUE(MORK_LIGHT_SAMPLE_ACTOR) ");\n"                               \
    "#ifdef CHECK_LIGHT\n"                                                                                             \
    "layout(location = 1) out vec4 check_light;\n"                                                                     \
    "vec3 light_factor;\n"                                                                                             \
    "vec3 lit_surface(vec3 albedo, float bright, float occlusion, float facing) {\n"                                   \
    "  light_factor = vec3(pow(bright, 1.0 / GAMMA) * CHECK_DARKEN);\n"                                                \
    "  return pow(albedo * (occlusion * facing), vec3(1.0 / GAMMA)) * light_factor;\n"                                 \
    "}\n"                                                                                                              \
    "vec3 lit_hue(vec3 lit, vec3 hue) {\n"                                                                             \
    "  light_factor *= hue;\n"                                                                                         \
    "  return lit * hue;\n"                                                                                            \
    "}\n"                                                                                                              \
    "vec3 lit_checked(vec3 lit, vec3 seen, float mark) {\n"                                                            \
    "  float brightest = max(light_factor.r, max(light_factor.g, light_factor.b));\n"                                  \
    "  check_light = vec4(min(pow(brightest, GAMMA), 1.0) + mark, seen);\n"                                            \
    "  return lit;\n"                                                                                                  \
    "}\n"                                                                                                              \
    "#else\n"                                                                                                          \
    "vec3 lit_surface(vec3 albedo, float bright, float occlusion, float facing) {\n"                                   \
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

/* The check run's readback: room for every pixel of the world's target. */
typedef struct LightCheck {
    MorkLightSample *samples;
    uint32_t pixels;
} LightCheck;

/* Makes room for `pixels`. False, after saying why on stderr, when there is no memory for them. */
bool light_check_init(LightCheck *check, uint32_t pixels);
void light_check_shutdown(LightCheck *check);

#ifdef MORK_BEAM_IDENTITY
/* Keep a colour picture after judging or compare it byte for byte with the last one kept. */
bool light_check_picture(LightCheck *check, sg_image image, int width, int height, bool compare);
#endif

/* Reads back `image`, the check's target, `width` by `height`, once the world's pass that drew it has
   ended, and has the core judge the pixels a world surface covers as a picture of `frame`, into
   `out`. False, after saying why on stderr, when the readback or the core fails. */
bool light_check_judge(LightCheck *check, MorkCore *core, sg_image image, int width, int height,
                       const MorkLightFrame *frame, MorkLightCheck *out);

#endif
