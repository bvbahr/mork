#include "frame_stats.h"

#include <stdlib.h>
#include <string.h>

static const char *const phase_names[PHASE_COUNT] = {"script", "walk", "gc"};

void frame_stats_begin(FrameStats *stats) {
    for (int phase = 0; phase < PHASE_COUNT; phase++) stats->ms[phase][stats->next] = 0.0f;
    stats->heap_bytes[stats->next] = 0;
    stats->next = (stats->next + 1) % FRAME_STATS_WINDOW;
    if (stats->count < FRAME_STATS_WINDOW) stats->count++;
}

static int current(const FrameStats *stats) {
    return (stats->next + FRAME_STATS_WINDOW - 1) % FRAME_STATS_WINDOW;
}

void frame_stats_record(FrameStats *stats, FramePhase phase, double ms) {
    stats->ms[phase][current(stats)] = (float)ms;
}

void frame_stats_record_heap(FrameStats *stats, size_t bytes) {
    stats->heap_bytes[current(stats)] = bytes;
}

static int by_value(const void *a, const void *b) {
    float x = *(const float *)a, y = *(const float *)b;
    return (x > y) - (x < y);
}

// The nearest-rank percentile of `sorted`.
static float percentile(const float *sorted, int count, int percent) {
    int rank = (percent * count + 99) / 100;
    return sorted[rank > 0 ? rank - 1 : 0];
}

void frame_stats_print(const FrameStats *stats, FILE *out) {
    if (stats->count == 0) return;
    float sorted[FRAME_STATS_WINDOW];
    fprintf(out, "stats over %d frames (ms):   p50     p99     max\n", stats->count);
    for (int phase = 0; phase < PHASE_COUNT; phase++) {
        memcpy(sorted, stats->ms[phase], sizeof(float) * (size_t)stats->count);
        qsort(sorted, (size_t)stats->count, sizeof(float), by_value);
        fprintf(out, "  %-6s %26.3f %7.3f %7.3f\n", phase_names[phase], percentile(sorted, stats->count, 50),
                percentile(sorted, stats->count, 99), sorted[stats->count - 1]);
    }
    size_t peak = 0;
    for (int i = 0; i < stats->count; i++) {
        if (stats->heap_bytes[i] > peak) peak = stats->heap_bytes[i];
    }
    fprintf(out, "  heap after gc: now %zu KiB, peak %zu KiB\n", stats->heap_bytes[current(stats)] >> 10, peak >> 10);
}
