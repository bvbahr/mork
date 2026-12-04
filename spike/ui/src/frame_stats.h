#ifndef FRAME_STATS_H
#define FRAME_STATS_H

#include <stdio.h>

// Rolling per-phase timings over the last FRAME_STATS_WINDOW frames.

enum { FRAME_STATS_WINDOW = 600 };

typedef enum { PHASE_SCRIPT, PHASE_WALK, PHASE_GC, PHASE_COUNT } FramePhase;

typedef struct FrameStats {
    float ms[PHASE_COUNT][FRAME_STATS_WINDOW];
    int count;  // samples held, up to the window
    int next;   // where the next frame's samples go
    size_t heap_bytes[FRAME_STATS_WINDOW];
} FrameStats;

// Starts a frame's samples; every phase reads 0 until recorded.
void frame_stats_begin(FrameStats *stats);
void frame_stats_record(FrameStats *stats, FramePhase phase, double ms);
void frame_stats_record_heap(FrameStats *stats, size_t bytes);

// One line per phase: p50, p99 and max over the window, then the heap after GC.
void frame_stats_print(const FrameStats *stats, FILE *out);

#endif
