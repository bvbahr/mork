#include "gpu_timer.h"

#include <string.h>

static void forget(GpuTimer *timer)
{
    memset(timer, 0, sizeof *timer);
    for (int slot = 0; slot < GPU_TIMER_RING; slot++) {
        timer->frames[slot] = -1;
    }
}

static GpuTimes untimed(int64_t frame)
{
    GpuTimes times = { .frame = frame };
    for (int stage = 0; stage < GPU_TIMER_MAX_STAGES; stage++) {
        times.milliseconds[stage] = -1;
    }
    return times;
}

#ifdef SOKOL_GLCORE

/* Timer queries are GL 3.3, past what <GL/gl.h> declares; sokol_gfx has no timers. Its GL backend
   issues each call as it is made, so a query brackets the draws made between begin and end. */
#define GL_GLEXT_PROTOTYPES
#include <GL/gl.h>
#include <GL/glext.h>

void gpu_timer_init(GpuTimer *timer)
{
    forget(timer);
    glGenQueries(GPU_TIMER_RING * GPU_TIMER_MAX_STAGES, &timer->queries[0][0]);
    timer->available = true;
}

void gpu_timer_shutdown(GpuTimer *timer)
{
    if (timer->available) {
        glDeleteQueries(GPU_TIMER_RING * GPU_TIMER_MAX_STAGES, &timer->queries[0][0]);
    }
    forget(timer);
}

GpuTimes gpu_timer_frame(GpuTimer *timer, int64_t frame)
{
    timer->slot = (timer->slot + 1) % GPU_TIMER_RING;
    int slot = timer->slot;
    GpuTimes times = untimed(timer->frames[slot]);
    for (int stage = 0; stage < GPU_TIMER_MAX_STAGES; stage++) {
        if (times.frame < 0 || !timer->used[slot][stage]) {
            continue;
        }
        GLuint64 nanoseconds = 0;
        glGetQueryObjectui64v(timer->queries[slot][stage], GL_QUERY_RESULT, &nanoseconds);
        times.milliseconds[stage] = (double)nanoseconds / 1e6;
        timer->used[slot][stage] = false;
    }
    timer->frames[slot] = frame;
    return times;
}

void gpu_timer_begin(GpuTimer *timer, int stage)
{
    if (!timer->available) {
        return;
    }
    timer->used[timer->slot][stage] = true;
    glBeginQuery(GL_TIME_ELAPSED, timer->queries[timer->slot][stage]);
}

void gpu_timer_end(GpuTimer *timer)
{
    if (timer->available) {
        glEndQuery(GL_TIME_ELAPSED);
    }
}

#else

void gpu_timer_init(GpuTimer *timer)
{
    forget(timer);
}

void gpu_timer_shutdown(GpuTimer *timer)
{
    forget(timer);
}

GpuTimes gpu_timer_frame(GpuTimer *timer, int64_t frame)
{
    (void)timer;
    return untimed(frame);
}

void gpu_timer_begin(GpuTimer *timer, int stage)
{
    (void)timer;
    (void)stage;
}

void gpu_timer_end(GpuTimer *timer)
{
    (void)timer;
}

#endif
