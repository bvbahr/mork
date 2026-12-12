#include "beam_probe.h"

#include <inttypes.h>
#include <math.h>
#include <stdio.h>

void beam_probe_account(BeamProbeLedger *ledger, const BeamProbeFrame *frame, const GpuTimes *times)
{
    if (!frame->drawn) {
        ledger->undrawn++;
        return;
    }
    bool matched = times != nullptr && frame->number != 0 && times->frame == frame->number
                && times->timed[GPU_SPAN_TERRAIN];
    int which = BEAM_PROBE_UNMATCHED;
    if (matched) {
        which = times->ns[GPU_SPAN_TERRAIN] > BEAM_PROBE_SLOW_NS ? BEAM_PROBE_SLOW : BEAM_PROBE_FAST;
    }
    BeamProbeClass *class = &ledger->classes[which];
    class->frames++;
    class->published += frame->published;
    class->listed += frame->listed;
    class->cone_rejected += frame->cone_rejected;
    class->terrain_ns += matched ? times->ns[GPU_SPAN_TERRAIN] : 0;
    for (int word = 0; word < BEAM_PROBE_WORDS; word++) {
        class->words[word] += frame->words[word];
    }
}

void beam_probe_cone_box(const float eye[3], const float look[3], float cos_half, float range_m, float soft_cosine,
                         float margin_m, float low[3], float high[3])
{
    float widest = cos_half - soft_cosine;
    for (int axis = 0; axis < 3; axis++) {
        low[axis] = eye[axis];
        high[axis] = eye[axis];
    }
    if (widest <= 0.0f) {
        /* Past a quarter turn the sector is more than a hemisphere: the whole sphere is held. */
        for (int axis = 0; axis < 3; axis++) {
            low[axis] = eye[axis] - range_m;
            high[axis] = eye[axis] + range_m;
        }
    } else {
        /* The extremes of a linear function over the sector lie at its apex, on its rim, or where an axis
           direction pierces its cap. The rim is the circle on the cap's edge. */
        float sine = sqrtf(fmaxf(0.0f, 1.0f - widest * widest));
        float rim_radius = range_m * sine;
        for (int axis = 0; axis < 3; axis++) {
            float centre = eye[axis] + look[axis] * range_m * widest;
            float reach = rim_radius * sqrtf(fmaxf(0.0f, 1.0f - look[axis] * look[axis]));
            low[axis] = fminf(low[axis], centre - reach);
            high[axis] = fmaxf(high[axis], centre + reach);
            if (look[axis] >= widest) {
                high[axis] = fmaxf(high[axis], eye[axis] + range_m);
            }
            if (-look[axis] >= widest) {
                low[axis] = fminf(low[axis], eye[axis] - range_m);
            }
        }
    }
    for (int axis = 0; axis < 3; axis++) {
        low[axis] -= margin_m;
        high[axis] += margin_m;
    }
}

static const char *const KIND_NAMES[BEAM_PROBE_KINDS] = { "terrain-fine", "terrain-coarse", "actors" };
static const char *const CLASS_NAMES[BEAM_PROBE_CLASSES] = { "slow", "fast", "unmatched" };
static const char *const HISTOGRAM_NAMES[BEAM_PROBE_HISTOGRAMS] = {
    [BEAM_PROBE_ATTEMPTED] = "attempted",
    [BEAM_PROBE_CLEAR] = "clear",
    [BEAM_PROBE_SKIPPABLE] = "skippable",
    [BEAM_PROBE_REMOTE_ATTEMPTED] = "remote-attempted",
    [BEAM_PROBE_REMOTE_CLEAR] = "remote-clear",
    [BEAM_PROBE_FRONT_ATTEMPTED] = "front-attempted",
    [BEAM_PROBE_FRONT_CLEAR] = "front-clear",
    [BEAM_PROBE_FRONT_SKIPPABLE] = "front-skippable",
    [BEAM_PROBE_BACK_ATTEMPTED] = "back-attempted",
    [BEAM_PROBE_BACK_CLEAR] = "back-clear",
    [BEAM_PROBE_BACK_SKIPPABLE] = "back-skippable",
    [BEAM_PROBE_REMOTE_WITH_OWN] = "remote-attempted-with-own-attempting",
};

void beam_probe_print(const BeamProbeLedger *ledger)
{
    printf("beam-probe: frames slow %" PRIu64 ", fast %" PRIu64 ", unmatched %" PRIu64 " (no GPU time of their own), "
           "undrawn %" PRIu64 ", from before the window %" PRIu64 ", unread at the end %" PRIu64 "\n",
           ledger->classes[BEAM_PROBE_SLOW].frames, ledger->classes[BEAM_PROBE_FAST].frames,
           ledger->classes[BEAM_PROBE_UNMATCHED].frames, ledger->undrawn, ledger->earlier, ledger->unread);
    for (int which = 0; which < BEAM_PROBE_CLASSES; which++) {
        const BeamProbeClass *class = &ledger->classes[which];
        if (class->frames == 0) {
            continue;
        }
        double frames = (double)class->frames;
        printf("beam-probe %s: %" PRIu64 " frames, terrain %.3f ms mean; a frame published %.2f, listed %.2f, "
               "rejected beyond the box and frustum by the cone test %.2f beams\n",
               CLASS_NAMES[which], class->frames, (double)class->terrain_ns / frames / 1e6,
               (double)class->published / frames, (double)class->listed / frames,
               (double)class->cone_rejected / frames);
        for (int kind = 0; kind < BEAM_PROBE_KINDS; kind++) {
            printf("beam-probe %s %s: fragments %" PRIu64 ", own beam attempted %" PRIu64 ", clear %" PRIu64
                   ", skippable %" PRIu64 "\n",
                   CLASS_NAMES[which], KIND_NAMES[kind], class->words[BEAM_PROBE_COUNTER_AT(kind, BEAM_PROBE_FRAGMENTS)],
                   class->words[BEAM_PROBE_COUNTER_AT(kind, BEAM_PROBE_OWN_ATTEMPTED)],
                   class->words[BEAM_PROBE_COUNTER_AT(kind, BEAM_PROBE_OWN_CLEAR)],
                   class->words[BEAM_PROBE_COUNTER_AT(kind, BEAM_PROBE_OWN_SKIPPABLE)]);
            /* A single point's counts are the unique counts. */
            int histograms = kind == BEAM_PROBE_COARSE ? BEAM_PROBE_HISTOGRAMS : BEAM_PROBE_FRONT_ATTEMPTED;
            for (int histogram = 0; histogram < histograms; histogram++) {
                printf("beam-probe %s %s %s, fragments by beams (last bin and more):", CLASS_NAMES[which],
                       KIND_NAMES[kind], HISTOGRAM_NAMES[histogram]);
                for (int bin = 0; bin < BEAM_PROBE_BINS; bin++) {
                    printf(" %" PRIu64, class->words[BEAM_PROBE_BIN_AT(kind, histogram, bin)]);
                }
                printf("\n");
            }
        }
    }
    fflush(stdout);
}
