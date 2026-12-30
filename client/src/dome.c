#include "dome.h"

#include <math.h>

/* A state's sky, encoded, each colour as 0xrrggbb. */
typedef struct DomeTable {
    uint32_t low_day;
    uint32_t upper_day;
    uint32_t glow;
    uint32_t cloud_light;
    uint32_t cloud_dark;
    uint32_t low_night;
    uint32_t upper_night;
    uint32_t cloud_night;
    /* The glow's strength under a high sun and a low one. */
    float glow_high;
    float glow_low;
    float cloud_amount;
    float cloud_from;
} DomeTable;

/* The night's clouds are the look study's of each palette, as the day's are. */
static const DomeTable WARM = {
    .low_day = 0xb2aa9a, .upper_day = 0x6d8598, .glow = 0xe8c896,
    .cloud_light = 0xe6d2ae, .cloud_dark = 0x8b9092,
    .low_night = 0x0a0d12, .upper_night = 0x090c14, .cloud_night = 0x151a22,
    .glow_high = 0.75f, .glow_low = 0.90f, .cloud_amount = 0.60f, .cloud_from = 0.12f,
};
static const DomeTable COLD = {
    .low_day = 0x9fa7ad, .upper_day = 0x858f98, .glow = 0xc4cacd,
    .cloud_light = 0xb4bbc0, .cloud_dark = 0x79838c,
    .low_night = 0x0a0d12, .upper_night = 0x090c14, .cloud_night = 0x161c23,
    .glow_high = 0.35f, .glow_low = 0.50f, .cloud_amount = 0.80f, .cloud_from = 0.10f,
};
/* The look study's `warm-worn` (task/look-ground, client/src/look_tune.h): the warm day under a glow of one strength, and
   a paler night at the horizon. */
static const DomeTable STUDY = {
    .low_day = 0xb2aa9a, .upper_day = 0x6d8598, .glow = 0xe8c896,
    .cloud_light = 0xe6d2ae, .cloud_dark = 0x8b9092,
    .low_night = 0x1a2029, .upper_night = 0x090c14, .cloud_night = 0x151a22,
    .glow_high = 0.75f, .glow_low = 0.75f, .cloud_amount = 0.60f, .cloud_from = 0.12f,
};

/* The sun's heights, in degrees, from which the sky is the day's and under which it is the night's. It goes over more
   slowly than the shade (daylight.c): the light on the ground lasts until the sun is as far down as this, and a sky that
   darkened before it would stand dark over lit ground. */
constexpr float DOME_DAY = 10.0f;
constexpr float DOME_NIGHT = -10.0f;
/* The height the stars come out from, once the sky behind them is mostly dark. They are whole at DOME_NIGHT. */
constexpr float STARS_FROM = -5.0f;

static float mix(float a, float b, float share)
{
    return a * (1.0f - share) + b * share;
}

/* How far `height` is on the way from `from` to `to`, from 0 to 1. */
static float way_from(float from, float to, float height)
{
    return fminf(fmaxf((height - from) / (to - from), 0.0f), 1.0f);
}

/* The channel `channel` of `colour`, from 0 to 1. */
static float channel_of(uint32_t colour, size_t channel)
{
    return (float)(colour >> (16 - 8 * channel) & 0xff) / 255.0f;
}

/* `night` to `day` by `share`, each the mean of `a`'s and `b`'s. */
static void colour_take(float out[static 3], const uint32_t night[static 2], const uint32_t day[static 2], float share)
{
    for (size_t channel = 0; channel < 3; channel++) {
        out[channel] = mix(mix(channel_of(night[0], channel), channel_of(night[1], channel), 0.5f),
                           mix(channel_of(day[0], channel), channel_of(day[1], channel), 0.5f), share);
    }
}

Dome dome_at(DaylightState state, uint32_t ms_of_day)
{
    const DomeTable *a = state == DAYLIGHT_STUDY ? &STUDY : state == DAYLIGHT_COLD ? &COLD : &WARM;
    const DomeTable *b = state == DAYLIGHT_HALFWAY ? &COLD : a;
    DaylightSun sun = daylight_sun(ms_of_day);
    float day = way_from(DOME_NIGHT, DOME_DAY, sun.height);
    Dome dome = { .stars = way_from(STARS_FROM, DOME_NIGHT, sun.height) };
    DomeUniforms *to = &dome.uniforms;
    CloudUniforms *clouds = &dome.clouds;
    colour_take(to->low, (uint32_t[]){ a->low_night, b->low_night }, (uint32_t[]){ a->low_day, b->low_day }, day);
    colour_take(to->upper, (uint32_t[]){ a->upper_night, b->upper_night },
                (uint32_t[]){ a->upper_day, b->upper_day }, day);
    colour_take(to->glow, (uint32_t[]){ 0, 0 }, (uint32_t[]){ a->glow, b->glow }, 1.0f);
    /* The sun is never overhead, so it has a bearing at every hour. */
    float level = hypotf(sun.toward[0], sun.toward[2]);
    to->low[3] = sun.toward[0] / level;
    to->upper[3] = sun.toward[2] / level;
    to->glow[3] = day * mix(mix(a->glow_low, b->glow_low, 0.5f), mix(a->glow_high, b->glow_high, 0.5f), sun.high);
    for (size_t axis = 0; axis < 3; axis++) {
        clouds->sun[axis] = sun.toward[axis];
    }
    const uint32_t cloud_night[] = { a->cloud_night, b->cloud_night };
    colour_take(clouds->cloud_light, cloud_night, (uint32_t[]){ a->cloud_light, b->cloud_light }, day);
    colour_take(clouds->cloud_dark, cloud_night, (uint32_t[]){ a->cloud_dark, b->cloud_dark }, day);
    clouds->cloud_light[3] = mix(a->cloud_amount, b->cloud_amount, 0.5f);
    clouds->cloud_dark[3] = mix(a->cloud_from, b->cloud_from, 0.5f);
    return dome;
}

/* The clouds' noise is the look study's to the bit (task/look-ground, client/src/look_facets.c), so that the clouds
   judged there are these. */

static uint32_t hashed(uint32_t x)
{
    x ^= x >> 16;
    x *= 0x7feb352du;
    x ^= x >> 15;
    x *= 0x846ca68bu;
    return x ^ x >> 16;
}

/* `hash` as a number from 0 to 1. */
static float unit(uint32_t hash)
{
    return (float)(hash & 0xffff) / 65535.0f;
}

/* Smooth noise over the plane, which comes round again after 64. */
static float drift(float x, float y)
{
    int left = (int)floorf(x), top = (int)floorf(y);
    float across = x - (float)left, down = y - (float)top, at[4];
    across = across * across * (3.0f - 2.0f * across);
    down = down * down * (3.0f - 2.0f * down);
    for (int i = 0; i < 4; i++) {
        at[i] = unit(hashed((uint32_t)((left + (i & 1)) & 63) + 64u * (uint32_t)((top + (i >> 1)) & 63) + 77u));
    }
    return mix(mix(at[0], at[1], across), mix(at[2], at[3], across), down);
}

/* How thick the clouds are at the lattice's corner `x`, `y`, from 0 to 1.03. */
static float thickness(int x, int y)
{
    float along = (float)x / 3.2f, away = (float)y / 5.0f;
    uint32_t speck = hashed((uint32_t)(x & 511) + 512u * (uint32_t)(y & 511) + 262144u * 5u);
    return 0.62f * drift(along * 0.9f + 11.0f, away * 1.6f + 11.0f) + 0.38f * drift(away * 2.3f + 3.0f, along * 2.3f + 3.0f)
         + 0.06f * (unit(speck) - 0.5f);
}

void dome_cloud_lattice(CloudLattice out)
{
    constexpr int HALF = CLOUD_SIDE / 2;
    for (int texel = 0; texel < CLOUD_SIDE * CLOUD_SIDE; texel++) {
        for (int corner = 0; corner < 4; corner++) {
            /* Corners from -HALF on: the texel of a corner under 0 is the one CLOUD_SIDE after it. */
            int x = (texel % CLOUD_SIDE + (corner & 1) + HALF) % CLOUD_SIDE - HALF;
            int y = (texel / CLOUD_SIDE + (corner >> 1) + HALF) % CLOUD_SIDE - HALF;
            out[texel][corner] = (uint16_t)lroundf(fminf(fmaxf(thickness(x, y) / 2.0f, 0.0f), 1.0f) * 65535.0f);
        }
    }
}
