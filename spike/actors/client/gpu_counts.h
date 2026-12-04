#ifndef GPU_COUNTS_H
#define GPU_COUNTS_H

#include <stdbool.h>
#include <stdint.h>

#include "gpu_timer.h"

// What the GPU did over a span of a frame, from GL pipeline statistics queries
// (ARB_pipeline_statistics_query): how often each stage ran, which says what a draw's time went
// to, such as vertices shaded again past the post-transform cache, or fragments shaded and then
// drawn over. Results come in frames late, through a ring as deep as the timer's.

typedef enum GpuCount {
    GPU_COUNT_VERTICES_SUBMITTED,
    GPU_COUNT_VERTEX_SHADER_INVOCATIONS,
    GPU_COUNT_PRIMITIVES_SUBMITTED,
    GPU_COUNT_PRIMITIVES_CLIPPED, // that leave clipping, back faces still among them
    GPU_COUNT_FRAGMENT_SHADER_INVOCATIONS,
    GPU_COUNTS,
} GpuCount;

typedef struct GpuCounter {
    bool available; // the driver has the queries
    uint32_t queries[GPU_TIMER_RING][GPU_COUNTS];
    long frames[GPU_TIMER_RING]; // which frame each slot counts
    bool counted[GPU_TIMER_RING]; // whether that frame's span was counted
    int slot;
} GpuCounter;

typedef struct GpuCountsOf {
    long frame; // -1 when no frame's counts came in
    uint64_t counts[GPU_COUNTS];
} GpuCountsOf;

void gpu_counter_init(GpuCounter *counter);
void gpu_counter_shutdown(GpuCounter *counter);

// What each count is called in a report.
const char *gpu_count_name(GpuCount count);

// Starts counting `frame`, returning the counts of the frame that last used this slot.
GpuCountsOf gpu_counter_frame(GpuCounter *counter, long frame);

// Brackets the span counted, once a frame.
void gpu_counter_begin(GpuCounter *counter);
void gpu_counter_end(GpuCounter *counter);

#endif
