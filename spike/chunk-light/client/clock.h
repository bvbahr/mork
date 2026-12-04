#ifndef CHUNK_LIGHT_CLOCK_H
#define CHUNK_LIGHT_CLOCK_H

#include <time.h>

/* Monotonic microseconds, for stage timings. */
static inline double clock_us(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec * 1e6 + (double)t.tv_nsec / 1e3;
}

#endif
