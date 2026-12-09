/* The measured window (measure.h). */

#include "measure.h"

#include <inttypes.h>
#include <stdio.h>

#include "gpu.h"
#include "platform.h"
#include "report.h"

void measure_init(Measure *measure, const MorkViewSettings *view)
{
    *measure = (Measure){ .limits = view->measure, .stage = view->measured ? MEASURE_WAITING : MEASURE_OFF };
}

bool measure_holds(const Measure *measure)
{
    return measure->stage != MEASURE_OFF && measure->stage != MEASURE_CLOSED && measure->stage != MEASURE_UNOPENED;
}

bool measure_frame_begin(Measure *measure, MorkCore *core, uint64_t now_ns)
{
    if (measure->stage == MEASURE_OPEN) {
        measure->frames++;
        return false;
    }
    if (measure->stage != MEASURE_OPENING) {
        return false;
    }
    if (mork_core_timings_clear(core) != MorkResult_Ok) {
        fprintf(stderr, "the core gave an error when asked to clear its timings\n");
    }
    gpu_timer_restart();
    measure->cpu_known = process_cpu_ns(&measure->cpu_ns);
    measure->stage = MEASURE_OPEN;
    measure->since_ns = now_ns;
    measure->frames = 1;
    report_launch_mark("measure-open");
    return true;
}

/* Whether every chunk within the view distance is held and meshed. */
static bool view_whole(const MorkWorldStats *world)
{
    return world->view_distance_chunks > 0 && world->view_distance_resident >= world->view_distance_chunks
        && world->view_distance_meshed >= world->view_distance_chunks;
}

static void print_window(const Measure *measure, uint64_t elapsed_ns, const MorkWorldStats *world, uint32_t runs_drawn)
{
    uint64_t cpu_ns = 0;
    bool cpu = measure->cpu_known && process_cpu_ns(&cpu_ns) && cpu_ns >= measure->cpu_ns;
    uint64_t resident = 0;
    bool resident_known = resident_bytes(&resident);
    uint64_t gpu_memory = 0;
    bool gpu_memory_known = gpu_memory_bytes(&gpu_memory);
    double seconds = (double)elapsed_ns / (double)NANOS_PER_SECOND;
    printf("window: %" PRIu64 " frames over %" PRIu64 " ms, %.1f fps; ", measure->frames, elapsed_ns / NANOS_PER_MILLI,
           seconds > 0.0 ? (double)measure->frames / seconds : 0.0);
    if (cpu) {
        printf("process cpu %" PRIu64 " ms; ", (cpu_ns - measure->cpu_ns) / NANOS_PER_MILLI);
    } else {
        printf("process cpu unknown; ");
    }
    if (resident_known) {
        printf("resident %" PRIu64 " bytes; ", resident);
    } else {
        printf("resident unknown; ");
    }
    if (gpu_memory_known) {
        printf("gpu memory %" PRIu64 " bytes; ", gpu_memory);
    } else {
        printf("gpu memory unknown; ");
    }
    printf("view %" PRIu32 "/%" PRIu32 "/%" PRIu32 " chunks at open, %" PRIu32 "/%" PRIu32 "/%" PRIu32
           " at close, %" PRIu32 " live pages, %" PRIu32 " runs drawn",
           measure->open_resident, measure->open_meshed, measure->open_chunks, world->view_distance_resident,
           world->view_distance_meshed, world->view_distance_chunks, world->pages_live, runs_drawn);
    if (!view_whole(world)) {
        printf("; not whole at close");
    }
    if (measure->frames < measure->limits.least_frames) {
        printf("; short of %" PRIu32 " frames", measure->limits.least_frames);
    }
    printf("\n");
    fflush(stdout);
}

bool measure_frame_end(Measure *measure, bool at_viewpoint, const MorkView *view, uint32_t runs_drawn)
{
    if (!measure_holds(measure) || measure->stage == MEASURE_OPENING) {
        return false;
    }
    uint64_t now = now_ns();
    const MorkWorldStats *world = &view->world;
    if (measure->stage == MEASURE_OPEN) {
        uint64_t elapsed = now - measure->since_ns;
        bool full = elapsed >= (uint64_t)measure->limits.window_ms * NANOS_PER_MILLI
                 && measure->frames >= measure->limits.least_frames;
        if (!full && elapsed < (uint64_t)measure->limits.longest_ms * NANOS_PER_MILLI) {
            return false;
        }
        print_window(measure, elapsed, world, runs_drawn);
        measure->stage = MEASURE_CLOSED;
        return true;
    }
    if (!at_viewpoint) {
        return false;
    }
    if (!measure->arrived) {
        measure->arrived = true;
        measure->arrived_ns = now;
    }
    /* The warm-up runs with the view whole, and starts again whenever it is not. */
    if (!view_whole(world)) {
        measure->stage = MEASURE_WAITING;
        if (now - measure->arrived_ns >= (uint64_t)measure->limits.longest_ms * NANOS_PER_MILLI) {
            printf("window: none, the view was not whole in %" PRIu32 " ms; view %" PRIu32 "/%" PRIu32 "/%" PRIu32
                   " chunks\n",
                   measure->limits.longest_ms, world->view_distance_resident, world->view_distance_meshed,
                   world->view_distance_chunks);
            fflush(stdout);
            measure->stage = MEASURE_UNOPENED;
            return false;
        }
        return false;
    }
    if (measure->stage == MEASURE_WAITING) {
        measure->stage = MEASURE_WARMING;
        measure->since_ns = now;
    }
    if (now - measure->since_ns >= (uint64_t)measure->limits.warmup_ms * NANOS_PER_MILLI) {
        measure->stage = MEASURE_OPENING;
        measure->open_resident = world->view_distance_resident;
        measure->open_meshed = world->view_distance_meshed;
        measure->open_chunks = world->view_distance_chunks;
    }
    return false;
}
