#include "beam_exposure.h"

#include <inttypes.h>
#include <stdio.h>

void beam_exposure_draw(BeamExposure *window, uint64_t number, BeamCounts beams)
{
    window->pending[number % GPU_TIMER_RING] = beams;
    window->frames[beams.published][beams.listed]++;
}

/* Keep earlier frames on ties so a later equal time cannot change the exposure at the cutoff. */
static void record(ExposureTimes *times, BeamCounts beams, uint64_t ns)
{
    uint64_t at = times->frames++;
    if (at >= EXPOSURE_SLOWEST) {
        at = EXPOSURE_SLOWEST - 1;
        if (times->slow[at].ns >= ns) {
            return;
        }
    }
    while (at > 0 && times->slow[at - 1].ns < ns) {
        times->slow[at] = times->slow[at - 1];
        at--;
    }
    times->slow[at] = (ExposureSample){ beams, ns };
}

void beam_exposure_time(BeamExposure *window, const GpuTimes *times)
{
    BeamCounts beams = window->pending[times->frame % GPU_TIMER_RING];
    printf("beam-split %" PRIu64 " %u %u %" PRIu64 " %" PRIu64 " %" PRIu64 " %d %d %d\n", times->frame,
           beams.published, beams.listed, times->ns[GPU_SPAN_TERRAIN], times->ns[GPU_SPAN_ACTORS],
           times->ns[GPU_SPAN_BOXES], times->timed[GPU_SPAN_TERRAIN], times->timed[GPU_SPAN_ACTORS],
           times->timed[GPU_SPAN_BOXES]);
    if (times->timed[GPU_SPAN_TERRAIN]) {
        record(&window->terrain, beams, times->ns[GPU_SPAN_TERRAIN]);
    }
    if (times->timed[GPU_SPAN_FRAME]) {
        record(&window->gpu, beams, times->ns[GPU_SPAN_FRAME]);
    }
}

static void tail(const char *span, const ExposureTimes *times)
{
    uint64_t count = times->frames == 0 ? 0 : times->frames / 100 + 1;
    printf("beam-exposure %s p99 tail of %" PRIu64 " timed (published/listed:ns):", span, times->frames);
    if (count > EXPOSURE_SLOWEST) {
        printf(" truncated");
        count = EXPOSURE_SLOWEST;
    }
    for (uint64_t at = 0; at < count; at++) {
        const ExposureSample *sample = &times->slow[at];
        printf(" %u/%u:%" PRIu64, sample->beams.published, sample->beams.listed, sample->ns);
    }
    printf("\n");
}

void beam_exposure_report(const BeamExposure *window)
{
    printf("beam-exposure all (published/listed:frames):");
    for (unsigned published = 0; published <= MORK_LIGHT_SLOTS; published++) {
        for (unsigned listed = 0; listed <= published; listed++) {
            uint64_t count = window->frames[published][listed];
            if (count != 0 || published == 0) {
                printf(" %u/%u:%" PRIu64, published, listed, count);
            }
        }
    }
    printf("\n");
    tail("gpu-terrain", &window->terrain);
    tail("gpu", &window->gpu);
}
