#ifndef STATS_H
#define STATS_H

#include <stdbool.h>
#include <stdio.h>

// Timings of one measure over a run, and the TSV report the bench also writes: one row per
// measure, so runs on different hosts line up by name.

typedef struct Samples {
    const char *measure;
    const char *unit;
    double *values;
    int count, capacity;
} Samples;

bool samples_init(Samples *samples, const char *measure, const char *unit, int capacity);
void samples_free(Samples *samples);
void samples_add(Samples *samples, double value);

// The bench's columns: host, measure, unit, n, p50, p99, max, mean.
void stats_write_header(FILE *file);
void stats_write_row(FILE *file, const char *host, Samples *samples);

#endif
