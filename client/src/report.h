#ifndef MORK_CLIENT_REPORT_H
#define MORK_CLIENT_REPORT_H

#include <stdint.h>

#include "mork_core.h"

/* The client's measurements, as lines a run's log is searched for (scripts/frame.sh):
     mark <name>: <ms> ms
     memory <block> frozen: block <bytes> bytes, footprints <bytes> bytes, resident <bytes> bytes
     memory at exit: resident <bytes> bytes|unknown; gpu memory <bytes> bytes|unknown
     timing <name> [<clock>]: p50 <low>..<high> p99 <low>..<high> max <us> mean <us> us, <n> counted
     queue: <n> refused, at most <n> out of <capacity>
   A percentile is the bounds of the histogram bucket it fell in, so its precision is stated
   rather than implied, and each timing names the clock it was read on: the wall, a thread's CPU
   or the GPU's, which are not the same measure. */

/* The wall time from `since_ns`, on the platform clock, to now. */
void report_mark(const char *name, uint64_t since_ns);
/* The wall time from the process's start to now. */
void report_launch_mark(const char *name);

/* A memory block of `bytes` the client set aside, for the core or for the UI host, is now fixed for
   its life: prints it, the sum of the blocks so fixed, and what the process holds resident. The
   client has one core and one UI host, so the sum is the process's. */
void report_block_frozen(const char *block, uint64_t bytes);
/* A block of `bytes` is the client's again. */
void report_block_freed(uint64_t bytes);
/* What the process holds resident and on the GPU as its visit ends, before any block is the client's
   again: the memory a run is judged by, as each block was frozen long before. */
void report_memory(void);

/* Counts `nanos` for one of the client's own timings; an error is said on stderr. */
void report_timing(MorkCore *core, MorkTiming timing, uint64_t nanos);

/* A span of the calling thread's CPU, for one of the client's timings. */
typedef struct CpuScope {
    uint64_t start_ns;
    bool started;
} CpuScope;

CpuScope cpu_scope_begin(void);
/* Counts the scope for `timing`. A scope whose clock could not be read is counted as untimed
   instead, and said at report_timings. */
void cpu_scope_end(MorkCore *core, MorkTiming timing, CpuScope scope);

/* Prints every timing the core holds that has counted anything. */
void report_timings(MorkCore *core);

/* Prints the workers' queue pressure since the core started, the join's included: the tasks refused
   at the bound, the most ever out, and the bound (MORK_MAX_QUEUED_TASKS). */
void report_queue(const MorkWorkerStats *workers);

#endif
