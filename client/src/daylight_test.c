#include "daylight.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "test_check.h"
#include "unit_test.h"

/* Content's shares by a face's number (content/local/view.ts). */
static const float SIDES[6] = { 0.8f, 0.8f, 0.5f, 1.0f, 0.65f, 0.65f };
constexpr uint32_t MS_A_MINUTE = 60000;
constexpr uint32_t MINUTES = 24 * 60;
constexpr uint32_t LEVELS = 15;

static ShadeUniforms shade_at(DaylightState state, uint32_t minute)
{
    DaylightLook look = { .shade = true, .state = state };
    return daylight_shade(&look, minute * MS_A_MINUTE, SIDES, LEVELS);
}

/* How bright a linear value is on the screen. */
static float shown(float linear)
{
    return powf(linear, 1.0f / SKY_GAMMA);
}

static void sun_checks(void)
{
    static const float KNOTS[][2] = {
        { 0.0f, -50.0f }, { 5.0f, -10.0f }, { 7.0f, 15.0f }, { 12.5f, 50.0f }, { 18.0f, 15.0f }, { 20.5f, -10.0f },
    };
    bool right = true;
    for (size_t i = 0; i < sizeof KNOTS / sizeof *KNOTS; i++) {
        right = right && fabsf(daylight_sun_height((uint32_t)(KNOTS[i][0] * 3600000.0f)) - KNOTS[i][1]) < 1e-3f;
    }
    check(right, "the sun stands as high at its hours as the design has it");
    float jump = 0.0f;
    for (uint32_t minute = 0; minute < MINUTES; minute++) {
        uint32_t next = (minute + 1) % MINUTES;
        float step = daylight_sun_height(next * MS_A_MINUTE) - daylight_sun_height(minute * MS_A_MINUTE);
        jump = fmaxf(jump, fabsf(step));
    }
    check(jump < 0.25f, "the sun goes up and down with no jump, over midnight too");
    /* The cosine and the sine of 50 degrees, and of 162 along the ground. */
    ShadeUniforms noon = shade_at(DAYLIGHT_WARM, 750);
    check(fabsf(noon.toward[0] + 0.6113f) < 1e-3f && fabsf(noon.toward[1] - 0.7660f) < 1e-3f
              && fabsf(noon.toward[2] - 0.1986f) < 1e-3f,
          "at half past twelve the light comes from the sun's own bearing");
    ShadeUniforms night = shade_at(DAYLIGHT_WARM, 0);
    check(night.toward[1] > 0.0f && night.beam[0] == night.beam[2], "at midnight it is the moon's, from over the ground");
}

/* What the shades asked about over a day come to. */
typedef struct ShadeSpread {
    /* The least any is, packed or not, and the most any is. */
    float least;
    float most;
    /* The farthest a packed shade lies from its own, on the screen, and the most steps one takes. */
    float apart;
    uint32_t steps;
    /* A shade not over 1 whose packed one is. */
    bool crossed;
    /* A ready entry other than the shade of its side or slant, packed. */
    bool unready;
    /* The most the sky's light from above and the moon's come to together. */
    float night;
} ShadeSpread;

static uint32_t spread_take(ShadeSpread *spread, const ShadeUniforms *shade, const float way[static 3])
{
    float of[4], back[4];
    shade_of(shade, way, of);
    uint32_t packed = shade_packed(of);
    shade_unpacked(packed, back);
    for (size_t k = 0; k < 4; k++) {
        spread->least = fminf(spread->least, fminf(of[k], back[k]));
        spread->most = fmaxf(spread->most, of[k]);
        spread->apart = fmaxf(spread->apart, fabsf(shown(of[k]) - shown(back[k])));
        uint32_t steps = packed >> 7 * k & SHADE_MOST;
        spread->steps = steps > spread->steps ? steps : spread->steps;
        spread->crossed = spread->crossed || (of[k] <= 1.0f && back[k] > 1.0f);
    }
    return packed;
}

/* Directions over the whole sphere, eight degrees apart, and toward the sun or the moon itself, where the shade is the
   most; and the six sides and the four slants by their true directions, up and away from where they rise to. */
static ShadeSpread spread_of(DaylightState state)
{
    constexpr int RINGS = 23;
    constexpr int ROUND = 45;
    constexpr float SLANT = 0.70710678f;
    static const float FACINGS[SHADE_READY][3] = {
        { -1, 0, 0 }, { 1, 0, 0 }, { 0, -1, 0 }, { 0, 1, 0 }, { 0, 0, -1 }, { 0, 0, 1 },
        { 0, SLANT, -SLANT }, { -SLANT, SLANT, 0 }, { 0, SLANT, SLANT }, { SLANT, SLANT, 0 },
    };
    ShadeSpread spread = { .least = 9.0f };
    for (uint32_t minute = 0; minute < MINUTES; minute++) {
        ShadeUniforms shade = shade_at(state, minute);
        for (int at = 0; at < RINGS * ROUND; at++) {
            float up = 1.0f - 2.0f * (float)(at / ROUND) / (float)(RINGS - 1);
            float out = sqrtf(1.0f - up * up), turn = (float)(at % ROUND) * 6.2831853f / (float)ROUND;
            spread_take(&spread, &shade, (float[3]){ out * cosf(turn), up, out * sinf(turn) });
        }
        spread_take(&spread, &shade, shade.toward);
        for (size_t entry = 0; entry < SHADE_READY; entry++) {
            uint32_t packed = spread_take(&spread, &shade, FACINGS[entry]);
            spread.unready = spread.unready || packed != shade.ready[entry];
        }
        if (daylight_sun_height(minute * MS_A_MINUTE) <= -5.0f) {
            for (size_t channel = 0; channel < 3; channel++) {
                spread.night = fmaxf(spread.night, shade.upper[channel] + shade.beam[channel]);
            }
        }
    }
    return spread;
}

static void bounds_checks(void)
{
    static const char *const NAMES[] = { "warm", "halfway", "cold" };
    for (int state = DAYLIGHT_WARM; state <= DAYLIGHT_COLD; state++) {
        ShadeSpread spread = spread_of((DaylightState)state);
        printf("daylight: %s shades from %.6f to %.4f, packed within %.5f on the screen, in up to %u steps\n",
               NAMES[state], (double)spread.least, (double)spread.most, (double)spread.apart, (unsigned)spread.steps);
        check(spread.least >= shade_floor(), "no shade goes under the floor, at any minute, any way, packed or not");
        check(spread.most <= 1.545f && spread.steps < SHADE_MOST, "the brightest shade has room as it is packed");
        check(spread.apart <= 0.003f, "a packed shade lies within .003 of its own on the screen");
        check(!spread.crossed, "no shade is packed to over 1 that is not over it");
        check(!spread.unready, "a ready entry is the shade of its side or slant, packed");
        check(spread.night <= 1.0f, "the night's sky and moon together make no more than full brightness");
    }
}

static void packing_checks(void)
{
    float back[4];
    shade_unpacked(shade_packed((float[4]){ shade_floor(), 1.0f, 0.0f, 9.0f }), back);
    check(back[0] == shade_floor() && back[1] == 1.0f, "the floor and 1 are packed exactly");
    check(back[2] == shade_floor() && fabsf(back[3] - 1.595f) < 1e-3f, "what is past either end is held to it");
}

/* Surfaces of no colour at noon in the warm light, by the brightness the design judged them at, their own being 1. */
static void look_checks(void)
{
    ShadeUniforms noon = shade_at(DAYLIGHT_WARM, 720);
    static const struct {
        float way[3];
        float shown;
    } LOOKS[] = { { { 0, 1, 0 }, 1.08f }, { { -1, 0, 0 }, 1.02f }, { { 1, 0, 0 }, 0.80f } };
    for (size_t i = 0; i < sizeof LOOKS / sizeof *LOOKS; i++) {
        float of[4];
        shade_of(&noon, LOOKS[i].way, of);
        float bright = shown(0.2126f * of[0] + 0.7152f * of[1] + 0.0722f * of[2]);
        check(fabsf(bright - LOOKS[i].shown) < 0.0055f, "a surface at noon is as bright as it was designed");
    }
}

static void word_checks(void)
{
    DaylightLook look;
    check(daylight_parse(&look, nullptr) && !look.shade && daylight_defines(&look)[0] == '\0',
          "with no words no shader takes a part of the trial");
    check(daylight_parse(&look, "shade,cold") && look.shade && look.state == DAYLIGHT_COLD && !look.proof,
          "the words name a part and a state");
    check(!daylight_parse(&look, "shade,colder"), "an unknown word is refused");
    check(daylight_parse(&look, "sky,cold") && look.sky && !look.clouds && !look.shade && daylight_defines(&look)[0] == '\0',
          "the sky goes without the shade, and puts nothing into the world's own stages");
    check(!daylight_parse(&look, "shade,clouds"), "clouds are refused without the sky they lie on");
    check(!daylight_parse(&look, "haze,shade"), "the haze is refused without the sky whose colours it takes");
    check(!daylight_parse(&look, "dither,tone"), "the dither is refused without the sky it is in");
    check(daylight_parse(&look, "sky,dither") && look.dither && daylight_defines(&look)[0] == '\0',
          "with it the dither goes into no shader of the world but the sky's own");
    check(daylight_parse(&look, "haze,sky") && strncmp(daylight_defines(&look), "#define HAZE\n", 13) == 0,
          "with it the haze goes into the world's stages, without the shade and the clouds");
    check(daylight_parse(&look, "tone,no-darker") && look.tone && look.no_darker && daylight_defines(&look)[0] == '\0',
          "the tone is of the window's draw, and in no shader of the world");
    check(!daylight_parse(&look, "no-darker"), "a tone that takes nothing is refused without the tone");
    check(daylight_parse(&look, "shade,sky,haze,study-shade") && daylight_shade_state(&look) == DAYLIGHT_STUDY
              && daylight_haze_state(&look) == DAYLIGHT_WARM && look.state == DAYLIGHT_WARM
              && strstr(daylight_defines(&look), "#define SHADE_STUDY\n") != nullptr,
          "the study's shade goes alone into the light of another state");
    check(daylight_parse(&look, "shade,sky,haze,study-haze") && daylight_haze_state(&look) == DAYLIGHT_STUDY
              && daylight_shade_state(&look) == DAYLIGHT_WARM
              && strstr(daylight_defines(&look), "#define SHADE_STUDY\n") == nullptr,
          "and so does its haze");
    check(!daylight_parse(&look, "study-shade"), "the study's shade is refused without the shade");
    check(!daylight_parse(&look, "sky,study-haze"), "the study's haze is refused without the haze");
    check(!daylight_parse(&look, "sky,clear-air"), "clear air is refused without the haze whose fog it keeps");
    check(!daylight_parse(&look, "half-sun"), "a fault in the shade is refused without the shade");
    check(!daylight_parse(&look, "figures"), "the shade of figures is refused without the shade");
    check(daylight_parse(&look, "figures,shade") && strstr(daylight_defines(&look), "#define SHADE_FIGURES\n") != nullptr,
          "with it figures are shaded as all else is");
    check(daylight_parse(&look, "shade") && look.state == DAYLIGHT_WARM, "the shade alone is warm");
    check(strstr(daylight_defines(&look), "SHADE_FIGURES") == nullptr, "and leaves figures as they are");
    static char source[16384];
    const char *with = daylight_vertex(source, sizeof source, &look, "#version 430\nbody");
    check(with != nullptr && strncmp(with, "#version 430\n#define SHADE\n", 27) == 0 && strstr(with, "}\nbody") != nullptr,
          "a stage takes a part that is on after its version line");
}

void daylight_checks(void)
{
    sun_checks();
    bounds_checks();
    packing_checks();
    look_checks();
    word_checks();
}
