#include "tone.h"

#include <math.h>

#include "test_check.h"
#include "unit_test.h"

constexpr uint32_t LEVELS = 15;
/* Of 255: the grid of colours goes from black to white by this on each channel. */
constexpr int GRID = 15;

typedef void Curve(const ToneUniforms *tone, bool no_darker, const float of[static 3], float out[static 3]);

/* What a curve does over all greys and the grid of colours. */
typedef struct ToneSpread {
    /* The most a channel is changed where the brightness is moonlit white's or less, and the most one loses anywhere. */
    float moved;
    float lost;
    /* The least that is left of a brightness, and the least and the most a channel comes out as. */
    float left;
    float least;
    float most;
    /* Whether each grey comes out brighter than the one before. */
    bool ordered;
} ToneSpread;

static float brightness(const float c[static 3])
{
    return 0.2126f * c[0] + 0.7152f * c[1] + 0.0722f * c[2];
}

/* How bright white under the moon is drawn, worked out apart from the client's, and never under what is shipped. */
static float start_of(float exponent)
{
    return fmaxf(powf(4.0f / 15.0f, exponent / 2.2f), 0.267f);
}

/* Takes in what the curve made of the colour `of`, and returns how bright that is. */
static float spread_over(ToneSpread *spread, Curve *curve, const ToneUniforms *tone, bool no_darker, float exponent,
                         const int of_255[static 3])
{
    const float of[3] = { (float)of_255[0] / 255.0f, (float)of_255[1] / 255.0f, (float)of_255[2] / 255.0f };
    float out[3];
    curve(tone, no_darker, of, out);
    float l = brightness(of);
    for (int c = 0; c < 3; c++) {
        spread->moved = l <= start_of(exponent) ? fmaxf(spread->moved, fabsf(out[c] - of[c])) : spread->moved;
        spread->lost = fmaxf(spread->lost, of[c] - out[c]);
        spread->least = fminf(spread->least, out[c]);
        spread->most = fmaxf(spread->most, out[c]);
    }
    spread->left = l > 0.0f ? fminf(spread->left, brightness(out) / l) : spread->left;
    return brightness(out);
}

static ToneSpread spread_of(Curve *curve, const ToneUniforms *tone, bool no_darker, float exponent)
{
    ToneSpread spread = { .left = 1.0f, .least = 1.0f, .ordered = true };
    float before = -1.0f;
    for (int grey = 0; grey <= 255; grey++) {
        float now = spread_over(&spread, curve, tone, no_darker, exponent, (const int[3]){ grey, grey, grey });
        spread.ordered = spread.ordered && now > before;
        before = now;
    }
    for (int red = 0; red <= 255; red += GRID) {
        for (int green = 0; green <= 255; green += GRID) {
            for (int blue = 0; blue <= 255; blue += GRID) {
                spread_over(&spread, curve, tone, no_darker, exponent, (const int[3]){ red, green, blue });
            }
        }
    }
    return spread;
}

static bool holds(const ToneSpread *spread)
{
    return spread->moved == 0.0f && spread->left >= 0.95f && spread->ordered && spread->least >= 0.0f
        && spread->most <= 1.0f;
}

/* A fault the checks must find: only the contrast fades in, and colour is taken and the tint put on from black up. */
static void toned_from_black(const ToneUniforms *tone, bool no_darker, const float of[static 3], float out[static 3])
{
    ToneUniforms contrast = *tone;
    contrast.grade[1] = contrast.tint[0] = contrast.tint[1] = contrast.tint[2] = 1.0f;
    float l = brightness(of);
    float coloured[3];
    for (int c = 0; c < 3; c++) {
        coloured[c] = fminf((l + (of[c] - l) * tone->grade[1]) * tone->tint[c], 1.0f);
    }
    toned(&contrast, no_darker, coloured, out);
}

void tone_checks(void)
{
    static const DaylightState STATES[] = { DAYLIGHT_WARM, DAYLIGHT_HALFWAY, DAYLIGHT_COLD };
    static const float EXPONENTS[] = { 1.0f, 1.5f, 2.2f, 3.0f, 5.0f };
    bool right = true, never = true, found = true;
    float left = 1.0f;
    for (size_t i = 0; i < sizeof STATES / sizeof *STATES; i++) {
        for (size_t k = 0; k < sizeof EXPONENTS / sizeof *EXPONENTS; k++) {
            ToneUniforms tone = tone_uniforms(STATES[i], EXPONENTS[k], LEVELS);
            ToneSpread spread = spread_of(toned, &tone, false, EXPONENTS[k]);
            right = right && holds(&spread);
            left = fminf(left, spread.left);
            spread = spread_of(toned, &tone, true, EXPONENTS[k]);
            never = never && holds(&spread) && spread.lost == 0.0f;
            spread = spread_of(toned_from_black, &tone, false, EXPONENTS[k]);
            found = found && !holds(&spread);
        }
    }
    check(right, "up to moonlit white the tone changes no colour, and above it takes a twentieth of a brightness at most "
                 "and keeps the greys' order, under any light curve");
    check(left < 0.952f, "of a brightness the tone leaves as little as the design says, and not %.4f", (double)left);
    check(never, "with `no-darker` no channel of any colour loses anything");
    check(found, "a tone that takes colour from black up is found out");
    /* A steeper light curve draws moonlit white darker, and a tone that began there would take too much. */
    ToneUniforms low = tone_uniforms(DAYLIGHT_WARM, 3.0f, LEVELS);
    low.grade[2] = powf(4.0f / 15.0f, 3.0f / 2.2f);
    ToneSpread spread = spread_of(toned, &low, false, 3.0f);
    check(spread.left < 0.95f && !holds(&spread), "a tone that begins lower under a steeper light curve is found out");
}
