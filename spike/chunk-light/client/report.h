#ifndef CHUNK_LIGHT_REPORT_H
#define CHUNK_LIGHT_REPORT_H

/* Samples and the TSV report, in the bench's format, so `chunk-light-bench compare` lines a
   client run on one host up with a run on another. */

#include <stdio.h>

typedef struct Samples {
    double *values;
    int count;
    int capacity;
} Samples;

void samples_push(Samples *s, double value);
void samples_free(Samples *s);

/* Opens `path` for the report and writes its header, with `renderer` among the host lines. */
FILE *report_open(const char *path, const char *renderer);
/* Writes one measure's p50 / p99 / max / mean, and prints it. */
void report_samples(FILE *tsv, const char *measure, const char *unit, const Samples *s);
void report_value(FILE *tsv, const char *measure, const char *unit, double value);

#endif
