#include "gpu.h"

#include <stdio.h>

#include "gl.h"
#include "platform.h"

/* A span is timed by a timestamp at its start and one at its end, so spans may nest. */
constexpr int GPU_STAMPS = 2 * GPU_SPANS;

static int stamp_of(GpuSpan span, bool end)
{
    return 2 * (int)span + (end ? 1 : 0);
}

static const char *gl_text(GLenum name)
{
    const char *text = (const char *)glGetString(name);
    return text != nullptr ? text : "unknown";
}

void gpu_describe(char *out, size_t capacity)
{
    snprintf(out, capacity, "vendor %s | renderer %s | version %s", gl_text(GL_VENDOR), gl_text(GL_RENDERER),
             gl_text(GL_VERSION));
}

static GLuint queries[GPU_TIMER_RING][GPU_STAMPS];

/* sokol_gfx's GL backend needs a context newer than timer queries, so making them cannot fail. */
static void queries_create(void)
{
    glGenQueries(GPU_TIMER_RING * GPU_STAMPS, &queries[0][0]);
}

static void queries_destroy(void)
{
    glDeleteQueries(GPU_TIMER_RING * GPU_STAMPS, &queries[0][0]);
}

static void query_stamp(int slot, int stamp)
{
    glQueryCounter(queries[slot][stamp], GL_TIMESTAMP);
}

static bool query_read(int slot, int stamp, uint64_t *ticks)
{
    GLint available = 0;
    glGetQueryObjectiv(queries[slot][stamp], GL_QUERY_RESULT_AVAILABLE, &available);
    if (!available) {
        return false;
    }
    GLuint64 at = 0;
    glGetQueryObjectui64v(queries[slot][stamp], GL_QUERY_RESULT, &at);
    *ticks = at;
    return true;
}

void gpu_report(void)
{
    char description[GPU_DESCRIPTION_BYTES];
    gpu_describe(description, sizeof description);
    printf("gpu %s\n", description);
    fflush(stdout);
}

static struct {
    bool live;
    /* Whether the first frame has gone by. It goes untimed: it carries the one-time setup of the
       context. */
    bool started;
    /* Whether a frame was begun and not yet ended. */
    bool timing;
    int slot;
    /* Whether the slot's frame was begun and its results not yet read. */
    bool pending[GPU_TIMER_RING];
    /* The number of the frame each slot holds, and of the frame last begun. */
    uint64_t frame_of[GPU_TIMER_RING];
    uint64_t frames;
    /* The stamps the slot's frame took. */
    bool taken[GPU_TIMER_RING][GPU_STAMPS];
    uint64_t dropped;
} timer;

/* Reads the slot's frame into `times`; false when any of its results is not in. */
static bool read_slot(int slot, GpuTimes *times)
{
    *times = (GpuTimes){};
    for (int span = 0; span < GPU_SPANS; span++) {
        int start = stamp_of((GpuSpan)span, false);
        int stop = stamp_of((GpuSpan)span, true);
        if (!timer.taken[slot][start] || !timer.taken[slot][stop]) {
            continue;
        }
        uint64_t began = 0;
        uint64_t ended = 0;
        if (!query_read(slot, start, &began) || !query_read(slot, stop, &ended)) {
            return false;
        }
        if (ended >= began) {
            /* GL's timestamps are in nanoseconds. */
            times->ns[span] = ended - began;
            times->timed[span] = true;
        }
    }
    times->frame = timer.frame_of[slot];
    return times->timed[GPU_SPAN_FRAME];
}

static void stamp(GpuSpan span, bool end)
{
    int which = stamp_of(span, end);
    if (timer.timing && !timer.taken[timer.slot][which]) {
        query_stamp(timer.slot, which);
        timer.taken[timer.slot][which] = true;
    }
}

void gpu_timer_init(void)
{
    timer = (typeof(timer)){};
    queries_create();
    timer.live = true;
}

void gpu_timer_shutdown(void)
{
    if (timer.live) {
        /* Frames whose results were never read went untimed, as any other dropped one. */
        for (int slot = 0; slot < GPU_TIMER_RING; slot++) {
            timer.dropped += timer.pending[slot] ? 1 : 0;
        }
        queries_destroy();
    }
    timer.live = false;
}

void gpu_timer_restart(void)
{
    for (int slot = 0; slot < GPU_TIMER_RING; slot++) {
        timer.pending[slot] = false;
    }
    timer.dropped = 0;
}

bool gpu_timer_begin(GpuTimes *times)
{
    if (!timer.live) {
        return false;
    }
    timer.frames++;
    if (!timer.started) {
        timer.started = true;
        return false;
    }
    timer.slot = (timer.slot + 1) % GPU_TIMER_RING;
    bool got = false;
    if (timer.pending[timer.slot]) {
        got = read_slot(timer.slot, times);
        timer.dropped += got ? 0 : 1;
    }
    timer.frame_of[timer.slot] = timer.frames;
    for (int which = 0; which < GPU_STAMPS; which++) {
        timer.taken[timer.slot][which] = false;
    }
    timer.pending[timer.slot] = true;
    timer.timing = true;
    return got;
}

void gpu_timer_end(void)
{
    timer.timing = false;
}

void gpu_span_begin(GpuSpan span)
{
    stamp(span, false);
}

void gpu_span_end(GpuSpan span)
{
    stamp(span, true);
}

uint64_t gpu_timer_frame(void)
{
    return timer.live ? timer.frames : 0;
}

uint64_t gpu_timer_dropped(void)
{
    return timer.dropped;
}
