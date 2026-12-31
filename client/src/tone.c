#include "tone.h"

#include <math.h>

/* What a state's tone is made of: how much of the S-curve is mixed in, how much of the colour is left, and the tint, of
   255. */
typedef struct Tone {
    float contrast;
    float saturation;
    float tint[3];
} Tone;

static const Tone TONES[DAYLIGHT_STATES] = {
    [DAYLIGHT_WARM] = { 0.40f, 0.80f, { 255.0f, 250.0f, 242.0f } },
    [DAYLIGHT_HALFWAY] = { 0.40f, 0.76f, { 249.5f, 250.0f, 248.5f } },
    [DAYLIGHT_COLD] = { 0.40f, 0.72f, { 244.0f, 250.0f, 255.0f } },
    /* The look study's (task/look-ground, client/src/look_tune.h), under the curve of the others. */
    [DAYLIGHT_STUDY] = { 0.45f, 0.80f, { 255.0f, 250.0f, 242.0f } },
};
/* What every tint is multiplied by. */
constexpr float TINT_SHARE = 1.02f;

/* The level of the moon's light, and how bright white under it is drawn as shipped: below that a loss of contrast would
   be too large a share, so the tone begins no lower under a steeper light curve either. */
constexpr float MOONLIT_LEVEL = 4.0f;
constexpr float LEAST_START = 0.267f;

ToneUniforms tone_uniforms(DaylightState state, float light_exponent, uint32_t max_light)
{
    const Tone *of = &TONES[state];
    float moonlit = powf(MOONLIT_LEVEL / (float)max_light, light_exponent / SKY_GAMMA);
    float share = TINT_SHARE / 255.0f;
    return (ToneUniforms){
        .grade = { of->contrast, of->saturation, fmaxf(moonlit, LEAST_START) },
        .tint = { of->tint[0] * share, of->tint[1] * share, of->tint[2] * share },
    };
}

void toned(const ToneUniforms *tone, bool no_darker, const float of[static 3], float out[static 3])
{
    float l = (float)TONE_RED * of[0] + (float)TONE_GREEN * of[1] + (float)TONE_BLUE * of[2];
    float up = fminf(fmaxf((l - tone->grade[2]) / (float)TONE_RISE, 0.0f), 1.0f);
    float whole = up * up * (3.0f - 2.0f * up);
    float curved = 1.0f + tone->grade[0] * (l * (3.0f - 2.0f * l) - 1.0f);
    for (int c = 0; c < 3; c++) {
        float changed = (l + (of[c] - l) * tone->grade[1]) * curved * tone->tint[c];
        out[c] = fminf(fmaxf(of[c] + (changed - of[c]) * whole, 0.0f), 1.0f);
        out[c] = no_darker ? fmaxf(out[c], of[c]) : out[c];
    }
}
