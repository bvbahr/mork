#ifndef GPU_TIMER_H
#define GPU_TIMER_H

#include <stdbool.h>
#include <stdint.h>

// GPU time per stage of a frame, from GL timer queries. Results come in frames late, so queries
// rotate through a ring deep enough that reading the oldest never waits.

enum { GPU_TIMER_RING = 4, GPU_TIMER_MAX_STAGES = 4 };

typedef struct GpuTimer {
    uint32_t queries[GPU_TIMER_RING][GPU_TIMER_MAX_STAGES];
    bool used[GPU_TIMER_RING][GPU_TIMER_MAX_STAGES];
    long frames[GPU_TIMER_RING]; // which frame each slot timed; -1 when none
    int slot;
} GpuTimer;

typedef struct GpuTimes {
    long frame; // -1 when no frame's times came in
    double microseconds[GPU_TIMER_MAX_STAGES]; // negative for a stage not timed that frame
} GpuTimes;

void gpu_timer_init(GpuTimer *timer);
void gpu_timer_shutdown(GpuTimer *timer);

// Starts timing `frame`, returning the times of the frame that last used this slot.
GpuTimes gpu_timer_frame(GpuTimer *timer, long frame);

// Brackets a stage's GL commands; stages do not nest.
void gpu_timer_begin(GpuTimer *timer, int stage);
void gpu_timer_end(GpuTimer *timer);

#endif
