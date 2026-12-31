#include "haze.h"

#include <math.h>

#include "test_check.h"
#include "unit_test.h"

/* DESIGN.md's table: what is left of a surface by its distance, under a view of 128 m whose own fog begins at 80. */
static void share_checks(void)
{
    static const float METRES[] = { 12.0f, 24.0f, 48.0f, 80.0f, 96.0f, 112.0f };
    constexpr size_t DISTANCES = sizeof METRES / sizeof *METRES;
    static const struct {
        DaylightState state;
        float left[DISTANCES];
    } LEFT[] = {
        { DAYLIGHT_WARM, { 0.99f, 0.96f, 0.89f, 0.79f, 0.75f, 0.35f } },
        { DAYLIGHT_COLD, { 0.97f, 0.91f, 0.80f, 0.65f, 0.59f, 0.26f } },
        { DAYLIGHT_STUDY, { 0.98f, 0.91f, 0.76f, 0.58f, 0.33f, 0.14f } },
    };
    for (size_t i = 0; i < sizeof LEFT / sizeof *LEFT; i++) {
        const DaylightLook look = { .sky = true, .haze = true, .state = LEFT[i].state };
        SkyUniforms sky = {};
        haze_put(&sky, &look, &(DomeUniforms){});
        float from = haze_fog_start(&look, 128, 80.0f);
        for (size_t k = 0; k < DISTANCES; k++) {
            float fogged = fminf(fmaxf((METRES[k] - from) / (128.0f - from), 0.0f), 1.0f);
            float left =
                (1.0f - fogged) * expf(-powf(fmaxf(METRES[k] - sky.air[0], 0.0f) * sky.air[1], sky.air[2]));
            check(fabsf(left - LEFT[i].left[k]) < 0.006f, "the haze leaves of a surface what the design says");
        }
    }
}

void haze_checks(void)
{
    share_checks();
    const DaylightLook without = { .sky = true };
    check(haze_fog_start(&without, 128, 80.0f) == 80.0f, "without the haze the fog begins where the view has it");
    const DomeUniforms dome = { .low = { 1.0f, 2.0f, 3.0f, 4.0f }, .upper = { 6.0f }, .glow = { [3] = 5.0f } };
    SkyUniforms sky = {};
    check(sky_range(&sky).size == 2 * sizeof(float[4]) && sky_block(false).size == sky_range(&sky).size,
          "without it the sky's block is content's two vectors");
    haze_put(&sky, &(DaylightLook){ .haze = true }, &dome);
    check(sky_range(&sky).size == 6 * sizeof(float[4]) && sky_block(true).size == sky_range(&sky).size,
          "with it the dome's colours and the air follow them");
    SkyUniforms alone = {}, whole = {};
    const DaylightLook study = { .haze = true, .state = DAYLIGHT_STUDY }, only = { .haze = true, .study_haze = true };
    haze_put(&whole, &study, &dome);
    haze_put(&alone, &only, &dome);
    check(alone.air[0] == whole.air[0] && alone.air[1] == whole.air[1] && alone.air[2] == whole.air[2]
              && haze_fog_start(&only, 128, 80.0f) == 80.0f,
          "the study's haze alone is as thick as in the study's light, and leaves the fog where the view has it");
    const DaylightLook clear = { .haze = true, .clear_air = true };
    haze_put(&alone, &clear, &dome);
    check(alone.air[1] == 0.0f && haze_fog_start(&clear, 128, 80.0f) == 96.0f,
          "clear air takes nothing before the fog, which begins where it does under the haze");
    check(sky.dome[0] == dome.low[0] && sky.dome[3] == dome.low[3] && sky.dome[4] == dome.upper[0]
              && sky.dome[11] == dome.glow[3],
          "the haze takes the dome's own colours");
}
