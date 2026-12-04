#include "gpu_timer.h"

#include "gl_direct.h"

void gpu_timer_init(GpuTimer *timer) {
    *timer = (GpuTimer){0};
    glGenQueries(GPU_TIMER_RING * GPU_TIMER_MAX_STAGES, &timer->queries[0][0]);
    for (int slot = 0; slot < GPU_TIMER_RING; slot++) timer->frames[slot] = -1;
}

void gpu_timer_shutdown(GpuTimer *timer) {
    glDeleteQueries(GPU_TIMER_RING * GPU_TIMER_MAX_STAGES, &timer->queries[0][0]);
}

GpuTimes gpu_timer_frame(GpuTimer *timer, long frame) {
    timer->slot = (timer->slot + 1) % GPU_TIMER_RING;
    int slot = timer->slot;
    GpuTimes times = {.frame = timer->frames[slot]};
    for (int stage = 0; stage < GPU_TIMER_MAX_STAGES; stage++) {
        times.microseconds[stage] = -1;
        if (times.frame < 0 || !timer->used[slot][stage]) continue;
        GLuint64 nanoseconds = 0;
        glGetQueryObjectui64v(timer->queries[slot][stage], GL_QUERY_RESULT, &nanoseconds);
        times.microseconds[stage] = (double)nanoseconds / 1000.0;
        timer->used[slot][stage] = false;
    }
    timer->frames[slot] = frame;
    return times;
}

void gpu_timer_begin(GpuTimer *timer, int stage) {
    timer->used[timer->slot][stage] = true;
    glBeginQuery(GL_TIME_ELAPSED, timer->queries[timer->slot][stage]);
}

void gpu_timer_end(GpuTimer *timer) {
    (void)timer;
    glEndQuery(GL_TIME_ELAPSED);
}
