#include "gpu_counts.h"

#include <string.h>

#include "gl_direct.h"

static const struct {
    GLenum target;
    const char *name;
} counts[GPU_COUNTS] = {
    [GPU_COUNT_VERTICES_SUBMITTED] = {GL_VERTICES_SUBMITTED_ARB, "vertices submitted"},
    [GPU_COUNT_VERTEX_SHADER_INVOCATIONS] = {GL_VERTEX_SHADER_INVOCATIONS_ARB, "vertex shader invocations"},
    [GPU_COUNT_PRIMITIVES_SUBMITTED] = {GL_PRIMITIVES_SUBMITTED_ARB, "triangles submitted"},
    [GPU_COUNT_PRIMITIVES_CLIPPED] = {GL_CLIPPING_OUTPUT_PRIMITIVES_ARB, "triangles past clipping"},
    [GPU_COUNT_FRAGMENT_SHADER_INVOCATIONS] = {GL_FRAGMENT_SHADER_INVOCATIONS_ARB, "fragment shader invocations"},
};

static bool has_extension(const char *name) {
    GLint extensions = 0;
    glGetIntegerv(GL_NUM_EXTENSIONS, &extensions);
    for (GLint i = 0; i < extensions; i++) {
        if (!strcmp((const char *)glGetStringi(GL_EXTENSIONS, (GLuint)i), name)) return true;
    }
    return false;
}

void gpu_counter_init(GpuCounter *counter) {
    *counter = (GpuCounter){.available = has_extension("GL_ARB_pipeline_statistics_query")};
    if (counter->available) glGenQueries(GPU_TIMER_RING * GPU_COUNTS, &counter->queries[0][0]);
}

void gpu_counter_shutdown(GpuCounter *counter) {
    if (counter->available) glDeleteQueries(GPU_TIMER_RING * GPU_COUNTS, &counter->queries[0][0]);
}

const char *gpu_count_name(GpuCount count) {
    return counts[count].name;
}

GpuCountsOf gpu_counter_frame(GpuCounter *counter, long frame) {
    counter->slot = (counter->slot + 1) % GPU_TIMER_RING;
    int slot = counter->slot;
    GpuCountsOf of = {.frame = counter->counted[slot] ? counter->frames[slot] : -1};
    for (int c = 0; of.frame >= 0 && c < GPU_COUNTS; c++) {
        GLuint64 value = 0;
        glGetQueryObjectui64v(counter->queries[slot][c], GL_QUERY_RESULT, &value);
        of.counts[c] = value;
    }
    counter->frames[slot] = frame;
    counter->counted[slot] = false;
    return of;
}

// Queries of different targets run at once.
void gpu_counter_begin(GpuCounter *counter) {
    if (!counter->available) return;
    for (int c = 0; c < GPU_COUNTS; c++) glBeginQuery(counts[c].target, counter->queries[counter->slot][c]);
}

void gpu_counter_end(GpuCounter *counter) {
    if (!counter->available) return;
    for (int c = 0; c < GPU_COUNTS; c++) glEndQuery(counts[c].target);
    counter->counted[counter->slot] = true;
}
