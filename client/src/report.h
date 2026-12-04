#ifndef MORK_CLIENT_REPORT_H
#define MORK_CLIENT_REPORT_H

#include <stdint.h>

#include "mork_core.h"

/* The client's measurements, as lines a run's log is searched for (scripts/frame.sh):
     mark <name>: <ms> ms
     memory <block> frozen: block <bytes> bytes, footprints <bytes> bytes, resident <bytes> bytes
     timing <name>: p50 <low>..<high> p99 <low>..<high> max <us> mean <us> us, <n> counted
   A percentile is the bounds of the histogram bucket it fell in, so its precision is stated
   rather than implied. */

/* The wall time from `since_ns` to now, on the platform clock. */
void report_mark(const char *name, uint64_t since_ns);

/* A memory block of `bytes` the client gave the core is now fixed for its life: prints it, the
   sum of the blocks the core holds, and what the process holds resident. The client has one core,
   so the sum is the process's. */
void report_block_frozen(const char *block, uint64_t bytes);
/* A block of `bytes` is the client's again. */
void report_block_freed(uint64_t bytes);

/* Counts `nanos` for one of the client's own timings; a refusal is said on stderr. */
void report_timing(MorkCore *core, MorkTiming timing, uint64_t nanos);

/* Prints every timing the core holds that has counted anything. */
void report_timings(MorkCore *core);

#endif
