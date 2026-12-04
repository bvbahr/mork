#ifndef MORK_CLIENT_GPU_TIMER_H
#define MORK_CLIENT_GPU_TIMER_H

#include <stdint.h>

/* GPU time per stage of a frame, from GL timer queries. A frame's results come in some frames
   later, so the queries rotate through a ring deep enough that reading the oldest never stalls. On
   a backend other than GL nothing is timed, and every time reads as not taken. */

constexpr int GPU_TIMER_RING = 4;
constexpr int GPU_TIMER_MAX_STAGES = 4;

typedef struct GpuTimer {
    uint32_t queries[GPU_TIMER_RING][GPU_TIMER_MAX_STAGES];
    bool used[GPU_TIMER_RING][GPU_TIMER_MAX_STAGES];
    /* Which frame each slot timed; negative when none. */
    int64_t frames[GPU_TIMER_RING];
    int slot;
    bool available;
} GpuTimer;

typedef struct GpuTimes {
    /* Negative when no frame's times came in. */
    int64_t frame;
    /* Negative for a stage not timed that frame. */
    double milliseconds[GPU_TIMER_MAX_STAGES];
} GpuTimes;

/* After the graphics backend is set up. */
void gpu_timer_init(GpuTimer *timer);
void gpu_timer_shutdown(GpuTimer *timer);

/* Starts timing `frame`, returning the times of the frame that last used this slot. */
GpuTimes gpu_timer_frame(GpuTimer *timer, int64_t frame);

/* Bracket a stage's commands; stages do not nest. */
void gpu_timer_begin(GpuTimer *timer, int stage);
void gpu_timer_end(GpuTimer *timer);

#endif
