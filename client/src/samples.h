#ifndef MORK_CLIENT_SAMPLES_H
#define MORK_CLIENT_SAMPLES_H

#include <stdio.h>

/* One measure's values over a run, reported as the rows a budget is judged by: p50, p99, max and
   mean by nearest rank, so that runs on different hosts line up by name. */

typedef struct Samples {
    const char *measure;
    const char *unit;
    double *values;
    int count;
    int capacity;
} Samples;

/* Room for `capacity` values, taken now so that adding never allocates. False when there is none. */
bool samples_init(Samples *samples, const char *measure, const char *unit, int capacity);
void samples_free(Samples *samples);
/* Values past the capacity are dropped. */
void samples_add(Samples *samples, double value);

/* The columns: measure, unit, n, p50, p99, max, mean. */
void samples_write_header(FILE *file);
/* Sorts the values, then writes their row. */
void samples_write_row(FILE *file, Samples *samples);

#endif
