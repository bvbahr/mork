#include "report.h"

#include <inttypes.h>
#include <stdio.h>

#include "platform.h"

/* The blocks the client set aside for the core and the UI host, frozen now. */
static uint64_t footprints;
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
    case MorkTiming_ActorsPump:
        return "actors-pump";
    case MorkTiming_ActorsScript:
        return "actors-script";
    case MorkTiming_GpuActors:
        return "gpu-actors";
    case MorkTiming_GpuUpload:
        return "gpu-upload";
    case MorkTiming_GpuTerrain:
        return "gpu-terrain";
    case MorkTiming_MeshJob:
        return "mesh-job";
    case MorkTiming_TerrainUpload:
        return "terrain-upload";
    case MorkTiming_Ui:
        return "ui";
    case MorkTiming_UiScript:
        return "ui-script";
    case MorkTiming_ColumnJob:
        return "column-job";
    case MorkTiming_EditShown:
        return "edit-shown";
    }
    return nullptr;
}

/* The clock each timing is read on, as MorkTiming documents it. */
static const char *timing_clock(MorkTiming timing)
{
    switch (timing) {
    case MorkTiming_Pump:
    case MorkTiming_WorkerJob:
    case MorkTiming_WorkerLatency:
    case MorkTiming_FrameInterval:
    case MorkTiming_ActorsPump:
    case MorkTiming_MeshJob:
    case MorkTiming_ColumnJob:
    case MorkTiming_EditShown:
        return "wall";
    case MorkTiming_Frame:
    case MorkTiming_Visit:
    case MorkTiming_Draw:
    case MorkTiming_ActorsScript:
    case MorkTiming_TerrainUpload:
    case MorkTiming_Ui:
    case MorkTiming_UiScript:
        return THREAD_CPU_CLOCK;
    case MorkTiming_Gpu:
    case MorkTiming_GpuActors:
    case MorkTiming_GpuUpload:
    case MorkTiming_GpuTerrain:
        return "gpu timer";
    }
    return nullptr;
}

void report_timings(MorkCore *core)
{
    /* Codes run from 0 with no gaps; the first without a name is past the last. */
    for (uint32_t code = 0; timing_name((MorkTiming)code) != nullptr; code++) {
        MorkTiming timing = (MorkTiming)code;
        MorkSummary summary = {};
        MorkResult read = mork_core_timing_summary(core, code, &summary);
        if (read != MorkResult_Ok) {
            fprintf(stderr, "the core gave an error for timing %s (result %u)\n", timing_name(timing), (unsigned)read);
        } else if (summary.count > 0) {
            printf("timing %s [%s]: p50 %" PRIu64 "..%" PRIu64 " p95 %" PRIu64 "..%" PRIu64 " p99 %" PRIu64 "..%" PRIu64
                   " max %" PRIu64 " mean %" PRIu64 " us, %" PRIu64 " counted\n",
                   timing_name(timing), timing_clock(timing), summary.p50_low_us, summary.p50_high_us,
                   summary.p95_low_us, summary.p95_high_us, summary.p99_low_us, summary.p99_high_us, summary.max_us,
                   summary.mean_us, summary.count);
        }
    }
    if (untimed_scopes > 0) {
        printf("untimed cpu scopes: %" PRIu64 ", their thread's CPU clock could not be read\n", untimed_scopes);
    }
    fflush(stdout);
}
