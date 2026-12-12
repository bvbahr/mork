/* The beam probe's accounting apart from the GPU (unit_test.h): a count's bin, a frame's counts put with the
   GPU time of its own frame number and with none when that frame's time did not come, and the box that holds a
   cone, which every sampled point of the cone, soft edge and all, lies in, for looks along and across the
   axes and for cones wider than a quarter turn. */

#include <math.h>
#include <string.h>

#include "beam_exposure.h"
#include "beam_probe.h"
#include "test_check.h"
#include "unit_test.h"

static BeamProbeFrame frame_of(uint64_t number, uint32_t listed)
{
    BeamProbeFrame frame = { .number = number, .drawn = true, .published = 8, .listed = listed, .cone_rejected = 3 };
    frame.words[BEAM_PROBE_COUNTER_AT(BEAM_PROBE_FINE, BEAM_PROBE_FRAGMENTS)] = 10;
    frame.words[BEAM_PROBE_BIN_AT(BEAM_PROBE_FINE, BEAM_PROBE_ATTEMPTED, 2)] = 4;
    return frame;
}

static GpuTimes times_of(uint64_t number, uint64_t terrain_ns, bool timed)
{
    GpuTimes times = { .frame = number };
    times.ns[GPU_SPAN_TERRAIN] = terrain_ns;
    times.timed[GPU_SPAN_TERRAIN] = timed;
    return times;
}

static void bins_checks(void)
{
    check(BEAM_PROBE_BIN(0) == 0, "no beams are the first bin");
    check(BEAM_PROBE_BIN(BEAM_PROBE_BINS - 2) == BEAM_PROBE_BINS - 2, "the last exact count has a bin of its own");
    check(BEAM_PROBE_BIN(BEAM_PROBE_BINS - 1) == BEAM_PROBE_BINS - 1, "the bin that many and more starts there");
    check(BEAM_PROBE_BIN(31) == BEAM_PROBE_BINS - 1, "a count past the bins is in the last");
    check(BEAM_PROBE_BIN_AT(BEAM_PROBE_ACTOR, BEAM_PROBE_HISTOGRAMS - 1, BEAM_PROBE_BINS - 1) + 1
              + BEAM_PROBE_COUNTERS == BEAM_PROBE_WORDS,
          "the words lay out to the last kind's last bin, then its counters");
}

static void ledger_checks(void)
{
    BeamProbeLedger ledger = {};
    BeamProbeFrame slow = frame_of(5, 6);
    BeamProbeFrame fast = frame_of(6, 2);
    BeamProbeFrame orphan = frame_of(7, 2);
    BeamProbeFrame untimed = frame_of(8, 2);
    BeamProbeFrame undrawn = { .number = 9 };
    GpuTimes slow_times = times_of(5, BEAM_PROBE_SLOW_NS + 1, true);
    GpuTimes fast_times = times_of(6, BEAM_PROBE_SLOW_NS, true);
    GpuTimes other_times = times_of(3, 20'000'000, true);
    GpuTimes untimed_times = times_of(8, 20'000'000, false);

    beam_probe_account(&ledger, &slow, &slow_times);
    beam_probe_account(&ledger, &fast, &fast_times);
    beam_probe_account(&ledger, &orphan, &other_times);
    beam_probe_account(&ledger, &untimed, &untimed_times);
    beam_probe_account(&ledger, &undrawn, &slow_times);
    beam_probe_account(&ledger, &orphan, nullptr);

    const BeamProbeClass *slow_class = &ledger.classes[BEAM_PROBE_SLOW];
    const BeamProbeClass *fast_class = &ledger.classes[BEAM_PROBE_FAST];
    const BeamProbeClass *lost = &ledger.classes[BEAM_PROBE_UNMATCHED];
    check(slow_class->frames == 1 && slow_class->listed == 6, "a frame over the share is a slow frame");
    check(fast_class->frames == 1 && fast_class->listed == 2, "a frame at the share is a fast one");
    check(slow_class->terrain_ns == BEAM_PROBE_SLOW_NS + 1, "a matched frame's own time is summed");
    check(lost->frames == 3, "a time of another frame, an untimed one and none are not the frame's: %llu frames",
          (unsigned long long)lost->frames);
    check(lost->terrain_ns == 0, "an unmatched frame takes no time that is not its own");
    check(ledger.undrawn == 1, "a frame that drew no world counts nothing");
    check(slow_class->words[BEAM_PROBE_BIN_AT(BEAM_PROBE_FINE, BEAM_PROBE_ATTEMPTED, 2)] == 4
              && slow_class->words[BEAM_PROBE_COUNTER_AT(BEAM_PROBE_FINE, BEAM_PROBE_FRAGMENTS)] == 10,
          "a frame's histogram and counters are added to its class's");
    check(slow_class->cone_rejected == 3 && slow_class->published == 8, "the CPU's counts are added to its class's");
}

/* A deterministic unit-interval stream. */
static float next_unit(uint32_t *state)
{
    *state = *state * 1664525u + 1013904223u;
    return (float)(*state >> 8) / (float)(1u << 24);
}

static void cone_box_checks(void)
{
    constexpr float EDGE = 0.06f;
    constexpr float RANGE = 30.0f;
    constexpr float MARGIN = 0.5f;
    constexpr float HALVES[] = { 0.97f, 0.8f, 0.3f, 0.05f, -0.4f };
    const float looks[][3] = {
        { 1, 0, 0 }, { 0, -1, 0 }, { 0, 0, 1 }, { 0.6f, 0.0f, -0.8f }, { 0.577350269f, 0.577350269f, 0.577350269f },
    };
    const float eye[3] = { 4.0f, -2.0f, 7.0f };
    uint32_t state = 12345;
    bool inside = true;
    bool tight = true;
    for (size_t half = 0; half < sizeof HALVES / sizeof *HALVES; half++) {
        for (size_t at = 0; at < sizeof looks / sizeof *looks; at++) {
            float low[3], high[3];
            beam_probe_cone_box(eye, looks[at], HALVES[half], RANGE, EDGE, MARGIN, low, high);
            /* Directions within the soft edge's angle of the look, to the range. */
            float widest = fmaxf(HALVES[half] - EDGE, -1.0f);
            for (int sample = 0; sample < 4000; sample++) {
                float direction[3];
                float length = 0.0f;
                for (int axis = 0; axis < 3; axis++) {
                    direction[axis] = 2.0f * next_unit(&state) - 1.0f;
                    length += direction[axis] * direction[axis];
                }
                length = sqrtf(length);
                if (length < 0.05f || length > 1.0f) {
                    continue;
                }
                float cosine = 0.0f;
                for (int axis = 0; axis < 3; axis++) {
                    direction[axis] /= length;
                    cosine += direction[axis] * looks[at][axis];
                }
                if (cosine < widest) {
                    continue;
                }
                float reach = RANGE * next_unit(&state);
                for (int axis = 0; axis < 3; axis++) {
                    float point = eye[axis] + direction[axis] * reach;
                    inside = inside && point >= low[axis] && point <= high[axis];
                }
            }
            if (HALVES[half] - EDGE > 0.0f) {
                /* A cone of under a quarter turn is not the whole sphere's box. */
                tight = tight && (high[0] - low[0] < 2.0f * RANGE + 2.0f * MARGIN || high[1] - low[1] < 2.0f * RANGE
                                  || high[2] - low[2] < 2.0f * RANGE);
            }
        }
    }
    check(inside, "every sampled point of every cone lies in its box");
    check(tight, "a cone narrower than a quarter turn has a box smaller than its sphere's");

    float low[3], high[3];
    beam_probe_cone_box(eye, looks[0], 0.97f, RANGE, EDGE, 0.0f, low, high);
    check(fabsf(low[0] - eye[0]) < 1e-4f && fabsf(high[0] - (eye[0] + RANGE)) < 1e-4f,
          "a cone along an axis reaches its range along it, from its apex");
    /* Its rim is a circle of 0.41 of the range's radius, widened by the soft edge's 0.06 of cosine. */
    check(high[1] - low[1] < RANGE, "and spreads across it by its rim's width alone");
}

static void exposure_checks(void)
{
    BeamExposure window = {};
    for (uint64_t frame = 1; frame <= EXPOSURE_SLOWEST + GPU_TIMER_RING + 1; frame++) {
        if (frame > GPU_TIMER_RING) {
            uint64_t read = frame - GPU_TIMER_RING;
            GpuTimes times = times_of(read, read, read != 1);
            times.timed[GPU_SPAN_FRAME] = true;
            times.ns[GPU_SPAN_FRAME] = EXPOSURE_SLOWEST + 2 - read;
            beam_exposure_time(&window, &times);
        }
        BeamCounts beams = frame == 1 ? (BeamCounts){} : (BeamCounts){ 8, 3 };
        beam_exposure_draw(&window, frame, beams);
    }
    check(window.frames[0][0] == 1 && window.frames[8][3] == EXPOSURE_SLOWEST + GPU_TIMER_RING,
          "all exposures include untimed frames");
    check(window.gpu.frames == EXPOSURE_SLOWEST + 1 && window.gpu.slow[0].beams.published == 0,
          "the slowest whole frame preceded the first terrain draw");
    check(window.terrain.frames == EXPOSURE_SLOWEST && window.terrain.slow[0].beams.listed == 3
              && window.terrain.slow[0].ns == EXPOSURE_SLOWEST + 1 && window.gpu.slow[EXPOSURE_SLOWEST - 1].ns == 2,
          "each span retains its own slow frames across ring reuse");
}

void beam_probe_checks(void)
{
    exposure_checks();
    bins_checks();
    ledger_checks();
    cone_box_checks();
}
