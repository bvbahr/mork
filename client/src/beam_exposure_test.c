#include "beam_exposure.h"
#include "test_check.h"
#include "unit_test.h"

void beam_exposure_checks(void)
{
    BeamExposure window = {};
    for (uint64_t frame = 1; frame <= EXPOSURE_SLOWEST + GPU_TIMER_RING + 1; frame++) {
        if (frame > GPU_TIMER_RING) {
            uint64_t read = frame - GPU_TIMER_RING;
            GpuTimes times = { .frame = read };
            times.ns[GPU_SPAN_TERRAIN] = read;
            times.timed[GPU_SPAN_TERRAIN] = read != 1;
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
