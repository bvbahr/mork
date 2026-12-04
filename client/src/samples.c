#include "samples.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

bool samples_init(Samples *samples, const char *measure, const char *unit, int capacity)
{
    memset(samples, 0, sizeof *samples);
    samples->measure = measure;
    samples->unit = unit;
    samples->values = malloc((size_t)capacity * sizeof *samples->values);
    samples->capacity = samples->values != nullptr ? capacity : 0;
    return samples->values != nullptr;
}

void samples_free(Samples *samples)
{
    free(samples->values);
    memset(samples, 0, sizeof *samples);
}

void samples_add(Samples *samples, double value)
{
    if (samples->count < samples->capacity) {
        samples->values[samples->count++] = value;
    }
}

static int ascending(const void *a, const void *b)
{
    double x = *(const double *)a;
    double y = *(const double *)b;
    return (x > y) - (x < y);
}

/* The smallest value at least `share` of them do not exceed. */
static double nearest_rank(const double *sorted, int count, double share)
{
    int rank = (int)ceil((double)count * share);
    if (rank < 1) {
        rank = 1;
    }
    return sorted[(rank > count ? count : rank) - 1];
}

void samples_write_header(FILE *file)
{
    fprintf(file, "measure\tunit\tn\tp50\tp99\tmax\tmean\n");
}

void samples_write_row(FILE *file, Samples *samples)
{
    int n = samples->count;
    if (n == 0) {
        fprintf(file, "%s\t%s\t0\t\t\t\t\n", samples->measure, samples->unit);
        return;
    }
    qsort(samples->values, (size_t)n, sizeof *samples->values, ascending);
    double sum = 0;
    for (int i = 0; i < n; i++) {
        sum += samples->values[i];
    }
    fprintf(file, "%s\t%s\t%d\t%.3f\t%.3f\t%.3f\t%.3f\n", samples->measure, samples->unit, n,
            nearest_rank(samples->values, n, 0.5), nearest_rank(samples->values, n, 0.99), samples->values[n - 1],
            sum / n);
}
