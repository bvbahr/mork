#ifndef FRAME_STATS_H
#define FRAME_STATS_H

#include <stdio.h>

// Timings of one kind of work, such as a script frame's CPU time: the median and p99 over the
// last FRAME_STATS_WINDOW samples, and over the whole run the worst sample and how many went over
// a budget. The last two are what show a single stall, which a percentile hides.

enum { FRAME_STATS_WINDOW = 600 };

typedef struct FrameStats {
    const char *name;
    double budget_ms;   // a sample over it counts as a stall; 0 for none
    float ms[FRAME_STATS_WINDOW];
    int count;          // samples held, up to the window
    int next;           // where the next sample goes
    long total;         // samples ever recorded
    long stalls;
    double max_ms;
} FrameStats;

void frame_stats_init(FrameStats *stats, const char *name, double budget_ms);
void frame_stats_record(FrameStats *stats, double ms);

void frame_stats_print_header(FILE *out);
// One line: samples, p50, p99, max and stalls; nothing when there are no samples.
void frame_stats_print(const FrameStats *stats, FILE *out);

#endif
