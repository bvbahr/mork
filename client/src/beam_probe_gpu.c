#include "beam_probe_gpu.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "camera.h"

/* The size of a voxel, as the beams' own (beams.c). */
constexpr float VOXEL_METRES = (float)MORK_CHUNK_EDGE_METRES / (float)MORK_CHUNK_EDGE_VOXELS;
/* How near the camera's eye a listed beam's eye is for the own beam: the core's API names no owner, and a
   flashlight is held at the hand. */
constexpr float OWN_EYE_METRES = 2.5f;
constexpr size_t COUNTER_BYTES = BEAM_PROBE_WORDS * sizeof(uint32_t);

static struct {
    bool enabled;
    bool ready;
    /* The frames begun, which number the ring's slots; and the first frame number of the measured window. */
    uint64_t begun;
    uint64_t window_start;
    int slot;
    sg_buffer buffers[GPU_TIMER_RING];
    sg_view views[GPU_TIMER_RING];
    /* Each slot's frame, held until its GPU time comes in. */
    BeamProbeFrame held[GPU_TIMER_RING];
    bool holds[GPU_TIMER_RING];
    BeamProbeLedger ledger;
} probe;

#ifdef SOKOL_GLCORE

/* Shader storage buffers and their clears are core GL past what GL/gl.h declares, so their prototypes are
   asked for. */
#define GL_GLEXT_PROTOTYPES
#include <GL/gl.h>

/* The probe's buffers are read and written behind sokol_gfx's back, as light_check.c reads its picture. */
static GLuint gl_buffer(sg_buffer buffer)
{
    return sg_gl_query_buffer_info(buffer).buf[0];
}

/* Zeroes the counters, then sets the own beam's slot plus one (0 for none). */
static void reset_counters(sg_buffer buffer, uint32_t own)
{
    uint32_t zero = 0;
    glBindBuffer(GL_SHADER_STORAGE_BUFFER, gl_buffer(buffer));
    glClearBufferData(GL_SHADER_STORAGE_BUFFER, GL_R32UI, GL_RED_INTEGER, GL_UNSIGNED_INT, &zero);
    if (own != 0) {
        glBufferSubData(GL_SHADER_STORAGE_BUFFER, 0, sizeof own, &own);
    }
    glBindBuffer(GL_SHADER_STORAGE_BUFFER, 0);
    sg_reset_state_cache();
}

static bool read_counters(sg_buffer buffer, uint32_t *words)
{
    glBindBuffer(GL_SHADER_STORAGE_BUFFER, gl_buffer(buffer));
    glMemoryBarrier(GL_BUFFER_UPDATE_BARRIER_BIT | GL_SHADER_STORAGE_BARRIER_BIT);
    while (glGetError() != GL_NO_ERROR) {
    }
    glGetBufferSubData(GL_SHADER_STORAGE_BUFFER, 0, COUNTER_BYTES, words);
    bool ok = glGetError() == GL_NO_ERROR;
    glBindBuffer(GL_SHADER_STORAGE_BUFFER, 0);
    sg_reset_state_cache();
    return ok;
}

#else

static void reset_counters(sg_buffer buffer, uint32_t own)
{
    (void)buffer;
    (void)own;
}

static bool read_counters(sg_buffer buffer, uint32_t *words)
{
    (void)buffer;
    (void)words;
    return false;
}

#endif

void beam_probe_enable(void)
{
    probe.enabled = true;
}

bool beam_probe_enabled(void)
{
    return probe.enabled;
}

void beam_probe_declare(sg_shader_desc *description, int view)
{
    if (probe.enabled) {
        description->views[view].storage_buffer = (sg_shader_storage_buffer_view){
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .readonly = false,
            .glsl_binding_n = BEAM_PROBE_BINDING,
        };
    }
}

bool beam_probe_init(void)
{
    if (!probe.enabled) {
        return true;
    }
#ifndef SOKOL_GLCORE
    fprintf(stderr, "beam probe: the beams are drawn by GL only\n");
    return false;
#else
    for (int slot = 0; slot < GPU_TIMER_RING; slot++) {
        /* Written by the fragment stage and cleared and read by GL calls, which sokol_gfx knows nothing of. */
        probe.buffers[slot] = sg_make_buffer(&(sg_buffer_desc){
            .usage = { .storage_buffer = true },
            .size = COUNTER_BYTES,
            .label = "beam probe counters",
        });
        probe.views[slot] = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = probe.buffers[slot] });
        if (sg_query_buffer_state(probe.buffers[slot]) != SG_RESOURCESTATE_VALID) {
            fprintf(stderr, "beam probe: the GPU refused a buffer of %zu bytes\n", COUNTER_BYTES);
            return false;
        }
        reset_counters(probe.buffers[slot], 0);
    }
    probe.ready = true;
    return true;
#endif
}

void beam_probe_shutdown(void)
{
    probe.ready = false;
}

sg_view beam_probe_view(void)
{
    return probe.ready ? probe.views[probe.slot] : (sg_view){};
}

/* Puts the held frame of `slot` in the ledger by `times`, its GPU times if they are its own. */
static void settle(int slot, const GpuTimes *times)
{
    BeamProbeFrame *frame = &probe.held[slot];
    probe.holds[slot] = false;
    if (frame->number != 0 && frame->number < probe.window_start) {
        probe.ledger.earlier++;
        return;
    }
    if (frame->drawn && !read_counters(probe.buffers[slot], frame->words)) {
        fprintf(stderr, "beam probe: frame %llu's counters could not be read\n", (unsigned long long)frame->number);
        frame->drawn = false;
    }
    beam_probe_account(&probe.ledger, frame, times);
}

void beam_probe_begin(const GpuTimes *times)
{
    if (!probe.ready) {
        return;
    }
    probe.slot = (int)(probe.begun++ % GPU_TIMER_RING);
    if (probe.holds[probe.slot]) {
        settle(probe.slot, times);
    }
    reset_counters(probe.buffers[probe.slot], 0);
    probe.held[probe.slot] = (BeamProbeFrame){ .number = gpu_timer_frame() };
    probe.holds[probe.slot] = true;
}

/* Where a listed beam's eye is, in metres from the camera's eye. */
static void eye_from_camera(const BeamUniforms *seen, int beam, const Camera *camera, float out[3])
{
    for (int axis = 0; axis < 3; axis++) {
        out[axis] = ((float)seen->frame[beam][axis] + seen->eye[beam][axis]) * VOXEL_METRES - camera->eye.offset[axis];
    }
}

void beam_probe_note(const BeamLights *lights, const Camera *camera, float aspect, const BeamUniforms *seen)
{
    if (!probe.ready) {
        return;
    }
    BeamProbeFrame *frame = &probe.held[probe.slot];
    frame->drawn = true;
    frame->published = (uint32_t)__builtin_popcountll(lights->live);
    frame->listed = (uint32_t)seen->count[0];
    frame->cone_rejected = 0;
    Frustum frustum;
    camera_frustum(camera, aspect, &frustum);
    float edge = strtof(BEAM_EDGE_COSINE, nullptr);
    uint32_t own = 0;
    float nearest = OWN_EYE_METRES;
    for (int beam = 0; beam < seen->count[0]; beam++) {
        float eye[3], low[3], high[3];
        eye_from_camera(seen, beam, camera, eye);
        /* A voxel of margin holds the coarse points' nudge and the float rounding. */
        beam_probe_cone_box(eye, seen->look[beam], seen->look[beam][3], seen->colour[beam][3] * VOXEL_METRES, edge,
                            VOXEL_METRES, low, high);
        frame->cone_rejected += frustum_may_see(&frustum, low, high) ? 0 : 1;
        float apart = sqrtf(eye[0] * eye[0] + eye[1] * eye[1] + eye[2] * eye[2]);
        if (apart < nearest) {
            nearest = apart;
            own = (uint32_t)seen->frame[beam][3] + 1;
        }
    }
    if (own != 0) {
        reset_counters(probe.buffers[probe.slot], own);
    }
}

void beam_probe_restart(void)
{
    if (!probe.ready) {
        return;
    }
    memset(&probe.ledger, 0, sizeof probe.ledger);
    /* The GPU timer's restart forgets every frame begun, so the window is the frames from the next. */
    probe.window_start = gpu_timer_frame() + 1;
}

void beam_probe_report(void)
{
    if (!probe.ready) {
        return;
    }
    BeamProbeLedger ledger = probe.ledger;
    for (int slot = 0; slot < GPU_TIMER_RING; slot++) {
        ledger.unread += probe.holds[slot] && probe.held[slot].number >= probe.window_start ? 1 : 0;
    }
    beam_probe_print(&ledger);
}
