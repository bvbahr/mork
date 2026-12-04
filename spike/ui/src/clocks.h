#ifndef CLOCKS_H
#define CLOCKS_H

#include <stdint.h>
#include <sys/types.h>  // clockid_t, which strict C17's time.h leaves out

// Monotonic wall time, comparable across threads.
int64_t clock_wall_ns(void);

// CPU time the calling thread has run.
int64_t clock_thread_cpu_ns(void);

// CPU time on `clock`, such as another thread's CPU clock; -1 when it cannot be read.
int64_t clock_read_ns(clockid_t clock);

double clock_ns_to_ms(int64_t ns);

// Monotonic wall time in seconds since the client started: small enough that a float keeps it to
// the millisecond for days, so timed things can travel in a draw list.
double clock_seconds(void);

#endif
