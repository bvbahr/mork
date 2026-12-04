#include "stats.h"

#include <math.h>
#include <stdlib.h>

bool samples_init(Samples *samples, const char *measure, const char *unit, int capacity) {
    *samples = (Samples){.measure = measure, .unit = unit, .capacity = capacity};
    samples->values = malloc((size_t)capacity * sizeof *samples->values);
    return samples->values != NULL;
}

void samples_free(Samples *samples) {
    free(samples->values);
    samples->values = NULL;
}

void samples_add(Samples *samples, double value) {
    if (samples->count < samples->capacity) samples->values[samples->count++] = value;
}

static int ascending(const void *a, const void *b) {
    double x = *(const double *)a, y = *(const double *)b;
    return (x > y) - (x < y);
}

// Nearest rank, as the bench takes it.
static double percentile(const double *sorted, int count, double p) {
    int rank = (int)ceil(count * p);
    if (rank < 1) rank = 1;
    if (rank > count) rank = count;
    return sorted[rank - 1];
}

void stats_write_header(FILE *file) { fprintf(file, "host\tmeasure\tunit\tn\tp50\tp99\tmax\tmean\n"); }

void stats_write_row(FILE *file, const char *host, Samples *samples) {
    int n = samples->count;
    if (n == 0) {
        fprintf(file, "%s\t%s\t%s\t0\t\t\t\t\n", host, samples->measure, samples->unit);
        return;
    }
    qsort(samples->values, (size_t)n, sizeof *samples->values, ascending);
    double sum = 0;
    for (int i = 0; i < n; i++) sum += samples->values[i];
    fprintf(file, "%s\t%s\t%s\t%d\t%.3f\t%.3f\t%.3f\t%.3f\n", host, samples->measure, samples->unit, n,
            percentile(samples->values, n, 0.5), percentile(samples->values, n, 0.99), samples->values[n - 1], sum / n);
}
