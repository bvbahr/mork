// clock_gettime and its clocks.
#define _POSIX_C_SOURCE 200809L

#include "clocks.h"

#include <time.h>

int64_t clock_read_ns(clockid_t clock) {
    struct timespec now;
    if (clock_gettime(clock, &now) != 0) return -1;
    return (int64_t)now.tv_sec * 1000000000 + now.tv_nsec;
}

int64_t clock_wall_ns(void) {
    return clock_read_ns(CLOCK_MONOTONIC);
}

int64_t clock_thread_cpu_ns(void) {
    return clock_read_ns(CLOCK_THREAD_CPUTIME_ID);
}

double clock_ns_to_ms(int64_t ns) {
    return (double)ns / 1e6;
}
