#include "frame_stats.h"

#include <stdlib.h>
#include <string.h>

void frame_stats_init(FrameStats *stats, const char *name, double budget_ms) {
    *stats = (FrameStats){.name = name, .budget_ms = budget_ms};
}

void frame_stats_record(FrameStats *stats, double ms) {
    stats->ms[stats->next] = (float)ms;
    stats->next = (stats->next + 1) % FRAME_STATS_WINDOW;
    if (stats->count < FRAME_STATS_WINDOW) stats->count++;
    stats->total++;
    if (ms > stats->max_ms) stats->max_ms = ms;
    if (stats->budget_ms > 0 && ms > stats->budget_ms) stats->stalls++;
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

void frame_stats_print_header(FILE *out) {
    fprintf(out, "%-22s %8s %8s %8s %9s %7s\n", "ms (p50/p99: last 600)", "samples", "p50", "p99", "max", "stalls");
}

void frame_stats_print(const FrameStats *stats, FILE *out) {
    if (stats->count == 0) return;
    float sorted[FRAME_STATS_WINDOW];
    memcpy(sorted, stats->ms, sizeof(float) * (size_t)stats->count);
    qsort(sorted, (size_t)stats->count, sizeof(float), by_value);
    fprintf(out, "  %-20s %8ld %8.3f %8.3f %9.3f", stats->name, stats->total, percentile(sorted, stats->count, 50),
            percentile(sorted, stats->count, 99), stats->max_ms);
    if (stats->budget_ms > 0) {
        fprintf(out, " %7ld\n", stats->stalls);
    } else {
        fprintf(out, " %7s\n", "-");
    }
}
