#include "report.h"

#include <inttypes.h>
#include <stdio.h>

#include "platform.h"

constexpr uint64_t NANOS_PER_MILLI = 1000000u;

/* The core's blocks the client holds frozen now. */
static uint64_t footprints;

void report_mark(const char *name, uint64_t since_ns)
{
    uint64_t elapsed = now_ns() - since_ns;
    printf("mark %s: %" PRIu64 ".%03" PRIu64 " ms\n", name, elapsed / NANOS_PER_MILLI,
           elapsed % NANOS_PER_MILLI / 1000u);
    fflush(stdout);
}

void report_block_frozen(const char *block, uint64_t bytes)
{
    footprints += bytes;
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

void report_block_freed(uint64_t bytes)
{
    footprints -= bytes;
}

void report_timing(MorkCore *core, MorkTiming timing, uint64_t nanos)
{
    MorkResult recorded = mork_core_record_timing(core, (uint32_t)timing, nanos);
    if (recorded != MorkResult_Ok) {
        fprintf(stderr, "the core refused timing %u (result %u)\n", (unsigned)timing, (unsigned)recorded);
    }
}

static const char *timing_name(MorkTiming timing)
{
    switch (timing) {
    case MorkTiming_Pump:
        return "pump";
    case MorkTiming_WorkerJob:
        return "worker-job";
    case MorkTiming_WorkerLatency:
        return "worker-latency";
    case MorkTiming_Frame:
        return "frame";
    case MorkTiming_FrameInterval:
        return "frame-interval";
    case MorkTiming_Visit:
        return "visit";
    case MorkTiming_Draw:
        return "draw";
    case MorkTiming_Gpu:
        return "gpu";
    }
    return nullptr;
}

void report_timings(MorkCore *core)
{
    /* Codes run from 0 with no gaps; the first without a name is past the last. */
    for (uint32_t code = 0; timing_name((MorkTiming)code) != nullptr; code++) {
        MorkSummary summary = {};
        MorkResult read = mork_core_timing_summary(core, code, &summary);
        if (read != MorkResult_Ok) {
            fprintf(stderr, "the core refused timing %s (result %u)\n", timing_name((MorkTiming)code),
                    (unsigned)read);
        } else if (summary.count > 0) {
            printf("timing %s: p50 %" PRIu64 "..%" PRIu64 " p99 %" PRIu64 "..%" PRIu64 " max %" PRIu64 " mean %" PRIu64
                   " us, %" PRIu64 " counted\n",
                   timing_name((MorkTiming)code), summary.p50_low_us, summary.p50_high_us, summary.p99_low_us,
                   summary.p99_high_us, summary.max_us, summary.mean_us, summary.count);
        }
    }
    fflush(stdout);
}
