#ifndef MORK_CLIENT_BEAM_EXPOSURE_H
#define MORK_CLIENT_BEAM_EXPOSURE_H

#include "gpu.h"
#include "mork_core.h"

/* The p99 rank is unknown until the window closes. Bound storage rather than allocating per
   draw, and flag truncation so a partial tail cannot pass for the whole tail. Count undrawn
   frames as zero to match the unfiltered timings. */
#define EXPOSURE_SLOWEST 256

typedef struct BeamCounts {
    uint32_t published;
    uint32_t listed;
} BeamCounts;

typedef struct ExposureSample {
    BeamCounts beams;
    uint64_t ns;
} ExposureSample;

typedef struct ExposureTimes {
    uint64_t frames;
    ExposureSample slow[EXPOSURE_SLOWEST];
} ExposureTimes;

typedef struct BeamExposure {
    BeamCounts pending[GPU_TIMER_RING];
    uint64_t frames[MORK_LIGHT_SLOTS + 1][MORK_LIGHT_SLOTS + 1];
    ExposureTimes terrain;
    ExposureTimes gpu;
} BeamExposure;

void beam_exposure_time(BeamExposure *window, const GpuTimes *times);
void beam_exposure_draw(BeamExposure *window, uint64_t number, BeamCounts beams);
void beam_exposure_report(const BeamExposure *window);

#endif
