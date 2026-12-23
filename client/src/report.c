#include "report.h"

#include <inttypes.h>
#include <stdio.h>

#include "budget.h"
#include "platform.h"

/* The ledger: the client's budget, and the blocks it set aside for the core and the UI host and its own arrays of the
   actors (actors_cull.h), frozen now. */
static Budget budget;
/* CPU scopes whose clock could not be read. */
static uint64_t untimed_scopes;

static void print_mark(const char *name, uint64_t elapsed_ns)
{
    printf("mark %s: %" PRIu64 ".%03" PRIu64 " ms\n", name, elapsed_ns / NANOS_PER_MILLI,
           elapsed_ns % NANOS_PER_MILLI / NANOS_PER_MICRO);
    fflush(stdout);
}

void report_mark(const char *name, uint64_t since_ns)
{
    print_mark(name, now_ns() - since_ns);
}

void report_launch_mark(const char *name)
{
    uint64_t age = 0;
    if (process_age_ns(&age)) {
        print_mark(name, age);
    } else {
        printf("mark %s: unknown, the system does not say when the process started\n", name);
        fflush(stdout);
    }
}

void report_budget(const MorkMemoryBudget *policy)
{
    uint64_t system = 0;
    if (system_memory_bytes(&system)) {
        budget.bytes = budget_bytes(policy, system);
        printf("budget: %" PRIu64 " bytes of the system's %" PRIu64 "\n", budget.bytes, system);
    } else {
        budget.bytes = budget_bytes(policy, 0);
        printf("budget: %" PRIu64 " bytes, its floor: the system does not say how much memory it has\n",
               budget.bytes);
    }
    fflush(stdout);
}

uint64_t report_allowance(void)
{
    return budget_left(&budget);
}

bool report_block_fits(const char *block, uint64_t bytes)
{
    if (bytes <= report_allowance()) {
        return true;
    }
    fprintf(stderr, "the %s block of %" PRIu64 " bytes is past the %" PRIu64 " the memory budget leaves it\n", block,
            bytes, report_allowance());
    return false;
}

void report_block_frozen(const char *block, uint64_t bytes)
{
    budget.frozen_bytes += bytes;
    uint64_t footprints = budget.frozen_bytes;
    uint64_t resident = 0;
    if (resident_bytes(&resident)) {
        printf("memory %s frozen: block %" PRIu64 " bytes, footprints %" PRIu64 " bytes, resident %" PRIu64
               " bytes\n",
               block, bytes, footprints, resident);
    } else {
        printf("memory %s frozen: block %" PRIu64 " bytes, footprints %" PRIu64 " bytes, resident unknown\n", block,
               bytes, footprints);
    }
    fflush(stdout);
}

void report_actors_frozen(uint32_t slots, uint64_t bytes)
{
    printf("memory session actors: %" PRIu32 " slots, %" PRIu64 " bytes over a session of none\n", slots, bytes);
    fflush(stdout);
}

void report_block_freed(uint64_t bytes)
{
    budget.frozen_bytes -= bytes;
}

void report_memory(void)
{
    uint64_t resident = 0;
    uint64_t gpu_memory = 0;
    printf("memory at exit: ");
    if (resident_bytes(&resident)) {
        printf("resident %" PRIu64 " bytes; ", resident);
    } else {
        printf("resident unknown; ");
    }
    if (gpu_memory_bytes(&gpu_memory)) {
        printf("gpu memory %" PRIu64 " bytes\n", gpu_memory);
    } else {
        printf("gpu memory unknown\n");
    }
    fflush(stdout);
}

void report_timing(MorkCore *core, MorkTiming timing, uint64_t nanos)
{
    MorkResult recorded = mork_core_record_timing(core, (uint32_t)timing, nanos);
    if (recorded != MorkResult_Ok) {
        fprintf(stderr, "the core gave an error for timing %u (result %u)\n", (unsigned)timing, (unsigned)recorded);
    }
}

CpuScope cpu_scope_begin(void)
{
    CpuScope scope = {};
    scope.started = thread_cpu_ns(&scope.start_ns);
    return scope;
}

void cpu_scope_end(MorkCore *core, MorkTiming timing, CpuScope scope)
{
    uint64_t end = 0;
    if (scope.started && thread_cpu_ns(&end) && end >= scope.start_ns) {
        report_timing(core, timing, end - scope.start_ns);
    } else {
        untimed_scopes++;
    }
}

void report_queue(const MorkWorkerStats *workers)
{
    printf("queue: %" PRIu64 " refused, at most %" PRIu64 " out of %" PRIu64 "\n", workers->refused,
           workers->most_out, (uint64_t)MORK_MAX_QUEUED_TASKS);
    fflush(stdout);
}

void report_timings(MorkCore *core)
{
    /* The core writes each timing's line, naming it and the clock it is read on (D-GFA2WEPZTFD5MWA7),
       as a profile holds it. */
    for (uint32_t code = 0; code < MORK_TIMINGS; code++) {
        MorkText line = {};
        MorkResult read = mork_core_timing_line(core, code, &line);
        if (read != MorkResult_Ok) {
            fprintf(stderr, "the core gave an error for timing %u (result %u)\n", (unsigned)code, (unsigned)read);
        } else if (line.chars[0] != '\0') {
            printf("%s\n", line.chars);
        }
    }
    if (untimed_scopes > 0) {
        printf("untimed cpu scopes: %" PRIu64 ", their thread's CPU clock could not be read\n", untimed_scopes);
    }
    fflush(stdout);
}
