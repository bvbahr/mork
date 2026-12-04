#include "report.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include "chunk_light.h"

void samples_push(Samples *s, double value)
{
    if (s->count == s->capacity) {
        int capacity = s->capacity == 0 ? 1024 : s->capacity * 2;
        double *values = realloc(s->values, (size_t)capacity * sizeof(double));
        if (values == NULL) {
            abort();
        }
        s->values = values;
        s->capacity = capacity;
    }
    s->values[s->count++] = value;
}

void samples_free(Samples *s)
{
    free(s->values);
    *s = (Samples){ 0 };
}

static void cpu_model(char *out, size_t size)
{
    out[0] = 0;
    FILE *f = fopen("/proc/cpuinfo", "r");
    if (f == NULL) {
        return;
    }
    char line[256];
    while (fgets(line, sizeof line, f) != NULL) {
        char *colon = strchr(line, ':');
        if (strncmp(line, "model name", 10) == 0 && colon != NULL) {
            snprintf(out, size, "%s", colon + 2);
            out[strcspn(out, "\n")] = 0;
            break;
        }
    }
    fclose(f);
}

FILE *report_open(const char *path, const char *renderer)
{
    FILE *tsv = fopen(path, "w");
    if (tsv == NULL) {
        perror(path);
        return NULL;
    }
    char host[256] = "", cpu[256];
    gethostname(host, sizeof host - 1);
    cpu_model(cpu, sizeof cpu);
    fprintf(tsv, "# host %s\n# cpu %s\n# renderer %s\n", host, cpu, renderer);
    fprintf(tsv, "edge\tmeasure\tunit\tn\tp50\tp99\tmax\tmean\n");
    return tsv;
}

static int by_value(const void *a, const void *b)
{
    double x = *(const double *)a, y = *(const double *)b;
    return (x > y) - (x < y);
}

void report_samples(FILE *tsv, const char *measure, const char *unit, const Samples *s)
{
    int n = s->count;
    double p50 = 0, p99 = 0, max = 0, mean = 0;
    if (n > 0) {
        double *sorted = malloc((size_t)n * sizeof(double));
        if (sorted == NULL) {
            abort();
        }
        memcpy(sorted, s->values, (size_t)n * sizeof(double));
        qsort(sorted, (size_t)n, sizeof(double), by_value);
        int i50 = (int)ceil(n * 0.5), i99 = (int)ceil(n * 0.99);
        p50 = sorted[(i50 < 1 ? 1 : i50) - 1];
        p99 = sorted[(i99 < 1 ? 1 : i99) - 1];
        max = sorted[n - 1];
        for (int i = 0; i < n; i++) {
            mean += sorted[i];
        }
        mean /= n;
        free(sorted);
    }
    printf("%-44s %-6s n=%-6d p50=%-10.2f p99=%-10.2f max=%-10.2f\n", measure, unit, n, p50, p99, max);
    fprintf(tsv, "%d\t%s\t%s\t%d\t%g\t%g\t%g\t%g\n", CL_EDGE, measure, unit, n, p50, p99, max, mean);
}

void report_value(FILE *tsv, const char *measure, const char *unit, double value)
{
    Samples one = { 0 };
    samples_push(&one, value);
    report_samples(tsv, measure, unit, &one);
    samples_free(&one);
}
