#include "daylight.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "haze.h"

constexpr float DEGREES = 0.017453292519943295f;
constexpr float MS_AN_HOUR = 3600000.0f;

/* A state's light, linear. */
typedef struct DaylightTable {
    float upper_day[3];
    float lower_day[3];
    float sun_high[3];
    float sun_low[3];
    float upper_night[3];
    float lower_night[3];
    float moon[3];
} DaylightTable;

/* The floor in a table: what is below it is raised to it (`table_of`), so that no table writes it rounded. */
#define F 0.0f

static const DaylightTable WARM = {
    .upper_day = { F, 0.684f, 0.951f },
    .lower_day = { F, 0.539f, 0.574f },
    .sun_high = { 0.950f, 0.652f, 0.402f },
    .sun_low = { 0.950f, 0.500f, 0.220f },
    .upper_night = { 0.65f, 0.65f, 0.65f },
    .lower_night = { F, F, F },
    .moon = { 0.35f, 0.35f, 0.35f },
};
static const DaylightTable COLD = {
    .upper_day = { 0.763f, 0.812f, 0.870f },
    .lower_day = { F, 0.583f, 0.656f },
    .sun_high = { 0.590f, 0.646f, 0.697f },
    .sun_low = { 0.590f, 0.580f, 0.560f },
    .upper_night = { 0.75f, 0.75f, 0.75f },
    .lower_night = { F, F, F },
    .moon = { 0.25f, 0.25f, 0.25f },
};
/* The look study's `warm-worn` as it drew it (task/look-ground, client/src/look_tune.h: a colour times its amount), whose
   sun is one the whole day. */
static const DaylightTable STUDY = {
    .upper_day = { 0.3268f, 0.4202f, 0.5815f },
    .lower_day = { 0.2500f, 0.2540f, 0.2702f },
    .sun_high = { 1.7500f, 1.2146f, 0.7548f },
    .sun_low = { 1.7500f, 1.2146f, 0.7548f },
    .upper_night = { 1.3188f, 1.3731f, 1.4853f },
    .lower_night = { 0.8404f, 0.7990f, 0.7587f },
    .moon = { 1.1168f, 1.2299f, 1.5000f },
};

#undef F

float shade_floor(void)
{
    return powf((float)SHADE_FLOOR_SHOWN, SKY_GAMMA);
}

/* The mean of `a` and `b`, neither below `least`. */
static void meet(float out[static 3], const float a[static 3], const float b[static 3], float least)
{
    for (size_t channel = 0; channel < 3; channel++) {
        out[channel] = 0.5f * (fmaxf(a[channel], least) + fmaxf(b[channel], least));
    }
}

static DaylightTable table_of(DaylightState state)
{
    if (state == DAYLIGHT_STUDY) {
        return STUDY;
    }
    const DaylightTable *a = state == DAYLIGHT_COLD ? &COLD : &WARM, *b = state == DAYLIGHT_WARM ? &WARM : &COLD;
    float least = shade_floor();
    DaylightTable table;
    meet(table.upper_day, a->upper_day, b->upper_day, least);
    meet(table.lower_day, a->lower_day, b->lower_day, least);
    meet(table.upper_night, a->upper_night, b->upper_night, least);
    meet(table.lower_night, a->lower_night, b->lower_night, least);
    meet(table.sun_high, a->sun_high, b->sun_high, 0.0f);
    meet(table.sun_low, a->sun_low, b->sun_low, 0.0f);
    meet(table.moon, a->moon, b->moon, 0.0f);
    return table;
}

/* `a` to `b` by `share`, held to 0 to 1, exactly either at its end. */
static float between(float a, float b, float share)
{
    float held = fminf(fmaxf(share, 0.0f), 1.0f);
    return held == 1.0f ? b : a + (b - a) * held;
}

float daylight_sun_height(uint32_t ms_of_day)
{
    static const float KNOTS[][2] = {
        { 0.0f, -50.0f }, { 5.0f, -10.0f }, { 7.0f, 15.0f }, { 12.5f, 50.0f },
        { 18.0f, 15.0f }, { 20.5f, -10.0f }, { 24.0f, -50.0f },
    };
    constexpr size_t LAST = sizeof KNOTS / sizeof *KNOTS - 1;
    float hour = (float)ms_of_day / MS_AN_HOUR;
    size_t knot = 1;
    while (knot < LAST && hour > KNOTS[knot][0]) {
        knot++;
    }
    const float *from = KNOTS[knot - 1], *to = KNOTS[knot];
    return between(from[1], to[1], (hour - from[0]) / (to[0] - from[0]));
}

/* The heights of the sun, in degrees, between which the looks go over into each other, and the height at which the sun
   and the moon shine whole. */
constexpr float SUN_HIGH = 35.0f;
constexpr float SUN_LOW = 10.0f;
constexpr float SUN_NIGHT = -5.0f;
constexpr float SUN_WHOLE = 5.0f;
/* Where the sun stands along the ground at its highest, at SUN_NOON, in degrees, and how far it goes in an hour. */
constexpr float SUN_BEARING = 162.0f;
constexpr float SUN_NOON = 12.5f;
constexpr float SUN_TURN = 15.0f;

DaylightSun daylight_sun(uint32_t ms_of_day)
{
    float height = daylight_sun_height(ms_of_day);
    float bearing = (SUN_BEARING + SUN_TURN * ((float)ms_of_day / MS_AN_HOUR - SUN_NOON)) * DEGREES;
    return (DaylightSun){
        .toward = { cosf(height * DEGREES) * cosf(bearing), sinf(height * DEGREES),
                    cosf(height * DEGREES) * sinf(bearing) },
        .height = height,
        .day = between(0.0f, 1.0f, (height - SUN_NIGHT) / (SUN_LOW - SUN_NIGHT)),
        .high = between(0.0f, 1.0f, (height - SUN_LOW) / (SUN_HIGH - SUN_LOW)),
    };
}

void shade_of(const ShadeUniforms *shade, const float n[static 3], float out[static 4])
{
    float up = 0.5f + 0.5f * n[1], facing = 0.0f, shut = 0.0f;
    for (size_t axis = 0; axis < 3; axis++) {
        facing += n[axis] * shade->toward[axis];
        shut += n[axis] * n[axis] * shade->sides[2 * axis + (n[axis] > 0.0f ? 1 : 0)];
    }
    for (size_t channel = 0; channel < 3; channel++) {
        out[channel] = between(shade->lower[channel], shade->upper[channel], up)
                     + shade->beam[channel] * fmaxf(facing, 0.0f);
    }
    out[3] = fmaxf(shut, shade_floor());
}

/* `of` packed as so many `steps` from `base` to 1. */
static uint32_t packed_by(const float of[static 4], float base, float steps)
{
    uint32_t packed = 0;
    for (size_t k = 0; k < 4; k++) {
        float step = floorf((of[k] - base) / (1.0f - base) * steps + 0.5f);
        packed |= (uint32_t)fminf(fmaxf(step, 0.0f), (float)SHADE_MOST) << 7 * k;
    }
    return packed;
}

uint32_t shade_packed(const float of[static 4])
{
    return packed_by(of, shade_floor(), (float)SHADE_STEPS);
}

void shade_unpacked(uint32_t packed, float out[static 4])
{
    float base = shade_floor();
    for (size_t k = 0; k < 4; k++) {
        out[k] = base + (1.0f - base) * ((float)(packed >> 7 * k & SHADE_MOST) / (float)SHADE_STEPS);
    }
}

ShadeUniforms daylight_shade(const DaylightLook *look, uint32_t ms_of_day, const float sides[static 6],
                             uint32_t max_light)
{
    DaylightState state = daylight_shade_state(look);
    DaylightTable table = table_of(state);
    DaylightSun at = daylight_sun(ms_of_day);
    float strength = fminf(fabsf(at.height) / SUN_WHOLE, 1.0f) * (look->half_sun ? 0.5f : 1.0f);
    bool sun = at.height > 0.0f;
    ShadeUniforms shade = {};
    ShadeUniforms *to = &shade;
    for (size_t axis = 0; axis < 3; axis++) {
        to->toward[axis] = sun ? at.toward[axis] : -at.toward[axis];
    }
    to->toward[3] = 2.0f / (float)max_light;
    for (size_t channel = 0; channel < 3; channel++) {
        to->upper[channel] = between(table.upper_night[channel], table.upper_day[channel], at.day);
        to->lower[channel] = between(table.lower_night[channel], table.lower_day[channel], at.day);
        to->beam[channel] =
            strength * (sun ? between(table.sun_low[channel], table.sun_high[channel], at.high) : table.moon[channel]);
    }
    memcpy(to->sides, sides, 6 * sizeof *sides);
    constexpr float SLANT = 0.70710678118654752f;
    static const float FACINGS[SHADE_READY][3] = {
        { -1.0f, 0.0f, 0.0f }, { 1.0f, 0.0f, 0.0f }, { 0.0f, -1.0f, 0.0f }, { 0.0f, 1.0f, 0.0f },
        { 0.0f, 0.0f, -1.0f }, { 0.0f, 0.0f, 1.0f },
        /* Up and away from where a slant rises to: +z, +x, -z and -x. */
        { 0.0f, SLANT, -SLANT }, { -SLANT, SLANT, 0.0f }, { 0.0f, SLANT, SLANT }, { SLANT, SLANT, 0.0f },
    };
    for (size_t entry = 0; entry < SHADE_READY; entry++) {
        float of[4];
        shade_of(to, FACINGS[entry], of);
        to->ready[entry] = state == DAYLIGHT_STUDY ? packed_by(of, 0.0f, (float)SHADE_STUDY_STEPS) : shade_packed(of);
    }
    return shade;
}

DaylightState daylight_shade_state(const DaylightLook *look)
{
    return look->study_shade ? DAYLIGHT_STUDY : look->state;
}

DaylightState daylight_haze_state(const DaylightLook *look)
{
    return look->study_haze ? DAYLIGHT_STUDY : look->state;
}

bool daylight_parse(DaylightLook *out, const char *words)
{
    *out = (DaylightLook){};
    const struct {
        const char *word;
        bool *flag;
    } flags[] = {
        { "shade", &out->shade },
        { "figures", &out->figures },
        { "sky", &out->sky },
        { "clouds", &out->clouds },
        { "haze", &out->haze },
        { "dither", &out->dither },
        { "tone", &out->tone },
        { "no-darker", &out->no_darker },
        { "study-shade", &out->study_shade },
        { "study-haze", &out->study_haze },
        { "clear-air", &out->clear_air },
        { "proof", &out->proof },
        { "low-shade", &out->low_shade },
        { "half-sun", &out->half_sun },
        { "sun-indoors", &out->sun_indoors },
        { "low-spot", &out->low_spot },
    };
    static const char *const STATES[DAYLIGHT_STATES] = {
        [DAYLIGHT_WARM] = "warm",
        [DAYLIGHT_HALFWAY] = "halfway",
        [DAYLIGHT_COLD] = "cold",
        [DAYLIGHT_STUDY] = "study",
    };
    const char *at = words == nullptr ? "" : words;
    while (*at != '\0') {
        size_t length = strcspn(at, ",");
        bool known = length == 0;
        for (size_t i = 0; i < sizeof flags / sizeof *flags; i++) {
            if (strlen(flags[i].word) == length && memcmp(flags[i].word, at, length) == 0) {
                *flags[i].flag = known = true;
            }
        }
        for (int state = 0; state < DAYLIGHT_STATES; state++) {
            if (strlen(STATES[state]) == length && memcmp(STATES[state], at, length) == 0) {
                out->state = (DaylightState)state;
                known = true;
            }
        }
        if (!known) {
            fprintf(stderr, "MORK_LIGHT has no part or state '%.*s'\n", (int)length, at);
            return false;
        }
        at += length;
        at += *at == ',' ? 1 : 0;
    }
    if (!out->shade && (out->proof || out->low_shade || out->half_sun || out->sun_indoors)) {
        fprintf(stderr, "MORK_LIGHT asks for a proof of the shade without 'shade'\n");
        return false;
    }
    if (out->figures && !out->shade) {
        fprintf(stderr, "MORK_LIGHT asks for 'figures' without 'shade'\n");
        return false;
    }
    if ((out->clouds || out->haze || out->dither) && !out->sky) {
        fprintf(stderr, "MORK_LIGHT asks for '%s' without 'sky'\n",
                out->clouds ? "clouds"
                : out->haze ? "haze"
                            : "dither");
        return false;
    }
    if (out->study_shade && !out->shade) {
        fprintf(stderr, "MORK_LIGHT asks for 'study-shade' without 'shade'\n");
        return false;
    }
    if ((out->study_haze || out->clear_air) && !out->haze) {
        fprintf(stderr, "MORK_LIGHT asks for '%s' without 'haze'\n", out->study_haze ? "study-haze" : "clear-air");
        return false;
    }
    if (out->no_darker && !out->tone) {
        fprintf(stderr, "MORK_LIGHT asks for 'no-darker' without 'tone'\n");
        return false;
    }
    return true;
}

const char *daylight_defines(const DaylightLook *look)
{
    static char defines[12288];
    int written = snprintf(defines, sizeof defines, "%s%s%s%s%s%s%s%s%s", look->low_spot ? "#define LIGHT_LOW_SPOT\n" : "",
                           look->shade ? "#define SHADE\n" : "", look->figures ? "#define SHADE_FIGURES\n" : "",
                           daylight_shade_state(look) == DAYLIGHT_STUDY ? "#define SHADE_STUDY\n" : "",
                           look->proof ? "#define SHADE_PROOF\n" : "", look->low_shade ? "#define SHADE_LOW\n" : "",
                           look->sun_indoors ? "#define SHADE_INDOORS\n" : "", look->shade ? DAYLIGHT_GLSL : "",
                           look->haze ? "#define HAZE\n" HAZE_GLSL : "");
    /* Everything it writes is known here, and fits: a source cut short would not compile. */
    return written > 0 && (size_t)written < sizeof defines ? defines : "";
}

const char *daylight_vertex(char *out, size_t capacity, const DaylightLook *look, const char *source)
{
    size_t version = strcspn(source, "\n") + 1;
    int written = snprintf(out, capacity, "%.*s%s%s", (int)version, source, daylight_defines(look), source + version);
    if (written < 0 || (size_t)written >= capacity) {
        fprintf(stderr, "daylight: a vertex stage's source is past its %zu bytes\n", capacity);
        return nullptr;
    }
    return out;
}
