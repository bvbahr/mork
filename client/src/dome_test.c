#include "dome.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "test_check.h"
#include "unit_test.h"

constexpr uint32_t MS_A_MINUTE = 60000;
constexpr uint32_t MINUTES = 24 * 60;
constexpr size_t NUMBERS = (sizeof(DomeUniforms) + sizeof(CloudUniforms)) / sizeof(float);

/* All a dome is drawn from but its stars, in one row. */
static void numbers_of(DaylightState state, uint32_t minute, float out[static NUMBERS])
{
    Dome dome = dome_at(state, minute % MINUTES * MS_A_MINUTE);
    memcpy(out, &dome.uniforms, sizeof dome.uniforms);
    memcpy(out + sizeof dome.uniforms / sizeof *out, &dome.clouds, sizeof dome.clouds);
}

/* The shader's colour takes these numbers in straight or in products of them, none over 1, so what a minute moves them by
   bounds what it moves the picture by. */
static void day_checks(void)
{
    static const char *const NAMES[DAYLIGHT_STATES] = { "warm", "halfway", "cold", "study" };
    for (int state = 0; state < DAYLIGHT_STATES; state++) {
        float most = 0.0f;
        uint32_t when = 0;
        bool within = true;
        for (uint32_t minute = 0; minute < MINUTES; minute++) {
            float now[NUMBERS], next[NUMBERS];
            numbers_of((DaylightState)state, minute, now);
            numbers_of((DaylightState)state, minute + 1, next);
            for (size_t i = 0; i < NUMBERS; i++) {
                within = within && fabsf(now[i]) <= 1.0f;
                if (fabsf(next[i] - now[i]) > most) {
                    most = fabsf(next[i] - now[i]);
                    when = minute;
                }
            }
        }
        printf("dome: a minute moves the %s sky's numbers by up to %.5f, at %02u:%02u\n", NAMES[state], (double)most,
               (unsigned)(when / 60), (unsigned)(when % 60));
        check(most < 0.015f, "no minute of the day moves the sky by a jump, midnight and the horizon included");
        check(within, "no number of the sky is past 1");
    }
}

static bool is_colour(const float of[static 3], uint32_t colour)
{
    bool same = true;
    for (size_t channel = 0; channel < 3; channel++) {
        same = same && lroundf(of[channel] * 255.0f) == (long)(colour >> (16 - 8 * channel) & 0xff);
    }
    return same;
}

static void hour_checks(void)
{
    Dome noon = dome_at(DAYLIGHT_WARM, 750 * MS_A_MINUTE), night = dome_at(DAYLIGHT_COLD, 0);
    check(is_colour(noon.uniforms.low, 0xb2aa9a) && is_colour(noon.uniforms.upper, 0x6d8598)
              && fabsf(noon.uniforms.glow[3] - 0.75f) < 1e-6f && noon.stars == 0.0f,
          "the high sun's sky has the day's colours and glow, and no stars");
    check(is_colour(night.uniforms.low, 0x0a0d12) && is_colour(night.uniforms.upper, 0x090c14)
              && night.uniforms.glow[3] == 0.0f && night.stars == 1.0f,
          "midnight has the night's colours, no glow and all the stars");
    check(dome_at(DAYLIGHT_WARM, (19 * 60 + 59) * MS_A_MINUTE).stars == 0.0f
              && dome_at(DAYLIGHT_WARM, (20 * 60 + 15) * MS_A_MINUTE).stars > 0.49f
              && dome_at(DAYLIGHT_WARM, (20 * 60 + 15) * MS_A_MINUTE).stars < 0.51f
              && dome_at(DAYLIGHT_WARM, (20 * 60 + 30) * MS_A_MINUTE).stars > 0.999f,
          "the stars come out from eight to half past, when the night's look begins");
    /* The sun is on the horizon at half past seven, half way between the day's sky and the night's. */
    Dome set = dome_at(DAYLIGHT_WARM, (19 * 60 + 30) * MS_A_MINUTE);
    check(fabsf(set.uniforms.low[0] - 0.5f * (0xb2 + 0x0a) / 255.0f) < 1e-3f, "the sky is half dark as the sun sets");
    check(is_colour(dome_at(DAYLIGHT_WARM, (20 * 60 + 31) * MS_A_MINUTE).uniforms.low, 0x0a0d12)
              && !is_colour(dome_at(DAYLIGHT_WARM, (20 * 60 + 15) * MS_A_MINUTE).uniforms.low, 0x0a0d12)
              && is_colour(dome_at(DAYLIGHT_WARM, 5 * 60 * MS_A_MINUTE - MS_A_MINUTE).uniforms.low, 0x0a0d12),
          "it is the night's from half past eight to five");
    Dome low = dome_at(DAYLIGHT_WARM, 18 * 60 * MS_A_MINUTE + 30 * MS_A_MINUTE);
    check(fabsf(low.uniforms.glow[3] - 0.90f) < 1e-4f, "a low sun's glow is the stronger");
    /* The cosine and the sine of 162 degrees. */
    check(fabsf(noon.uniforms.low[3] + 0.9511f) < 1e-3f && fabsf(noon.uniforms.upper[3] - 0.3090f) < 1e-3f,
          "the glow lies on the sun's bearing");
}

static void lattice_checks(void)
{
    static CloudLattice lattice;
    dome_cloud_lattice(lattice);
    bool joined = true;
    int thick = 0;
    for (int texel = 0; texel < CLOUD_SIDE * CLOUD_SIDE; texel++) {
        int x = texel % CLOUD_SIDE, y = texel / CLOUD_SIDE;
        int right = y * CLOUD_SIDE + (x + 1) % CLOUD_SIDE, down = (y + 1) % CLOUD_SIDE * CLOUD_SIDE + x;
        joined = joined && lattice[texel][1] == lattice[right][0] && lattice[texel][2] == lattice[down][0]
              && lattice[texel][3] == lattice[down][1];
        thick += (float)lattice[texel][0] * 2.0f / 65535.0f > 0.4f ? 1 : 0;
    }
    check(joined, "squares side by side have the same clouds at the corners they share, all the way round");
    check(thick > CLOUD_SIDE * CLOUD_SIDE / 10 && thick < CLOUD_SIDE * CLOUD_SIDE * 9 / 10,
          "the warm sky is neither clear nor covered");
}

void dome_checks(void)
{
    day_checks();
    hour_checks();
    lattice_checks();
}
