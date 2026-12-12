#ifndef MORK_CLIENT_BEAM_EXPOSURE_H
#define MORK_CLIENT_BEAM_EXPOSURE_H

#include "gpu.h"
#include "mork_core.h"

/* Ordinary runs: pair each result with the draw that issued it, before the ring slot is reused.
   No world drawn counts as zero exposure. Retain the slowest samples for exact nearest-rank tails
   through 25,599 timed frames per window; explicitly report truncation for longer visits. */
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
