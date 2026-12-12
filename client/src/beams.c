#include "beams.h"

#include <stdio.h>
#include <string.h>

#include "beam_probe_gpu.h"

static_assert(MORK_LIGHT_SLOTS <= 64, "a slot is a bit of the live mask");
static_assert((uint64_t)MORK_LIGHT_SLOTS * MORK_BEAM_BOX_WORDS * 32 <= UINT32_MAX,
              "every box's bits are numbered by the shader's uint");

static_assert(MORK_BEAM_BOX_SIDE <= 255, "the shader's walk packs a position and its steps left a byte an axis");

constexpr size_t BOX_BYTES = (size_t)MORK_BEAM_BOX_WORDS * sizeof(uint32_t);
constexpr size_t BOXES_BYTES = (size_t)MORK_LIGHT_SLOTS * BOX_BYTES;
constexpr float VOXEL_METRES = (float)MORK_CHUNK_EDGE_METRES / (float)MORK_CHUNK_EDGE_VOXELS;

const char *beams_shader(char *out, size_t capacity, const char *after, bool reference)
{
    /* Replay always uses plain walk-all, without the count probe's wrappers. */
    bool probed = !reference && beam_probe_enabled();
    const char *light = probed ? BEAMS_GLSL_LIGHT("    probe_side = 0;\n", "      probe_side = 1;\n")
                               : BEAMS_GLSL_LIGHT("", "");
    const char *walk = BEAMS_GLSL_START BEAMS_GLSL_READ BEAMS_GLSL_REST;
#ifdef MORK_BEAM_COST_PAIR
    /* The coarse bit is the OR of the block's two words. Try reading both without waiting on that bit. */
    if (!reference && !probed) {
        walk = BEAMS_GLSL_START
            "    uint lo = beams[base + (block << 1)], hi = beams[base + (block << 1) + 1u];\n"
            "    if ((lo | hi) != 0u) {\n"
            "      uint word = (ay & 2) == 0 ? lo : hi;\n" BEAMS_GLSL_REST;
    }
#endif
    int written = snprintf(out, capacity, "%s%s%s%s%s%s%s", BEAMS_GLSL_DECLS, BEAMS_GLSL_HELPERS, walk,
                           probed ? BEAM_PROBE_GLSL_WALK : "", light, probed ? BEAM_PROBE_GLSL_LIGHT : "", after);
    if (written < 0 || (size_t)written >= capacity) {
        fprintf(stderr, "beams: a shader's source is past its %zu bytes\n", capacity);
        return nullptr;
    }
    return out;
}

bool beams_init(BeamLights *lights)
{
#ifdef MORK_BEAM_COST_PAIR
    fprintf(stderr, "beam-cost: pair trial\n");
#endif
    memset(lights, 0, sizeof *lights);
    lights->boxes = sg_make_buffer(&(sg_buffer_desc){
        .usage = { .storage_buffer = true, .copy_dst = true },
        .size = BOXES_BYTES,
        .label = "beam boxes",
    });
    lights->staging = sg_make_buffer(&(sg_buffer_desc){
        .usage = { .staging_buffer = true, .write_transient = true, .copy_src = true },
        .size = BOXES_BYTES,
        .label = "beam boxes staging",
    });
    lights->boxes_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = lights->boxes });
    if (sg_query_buffer_state(lights->boxes) != SG_RESOURCESTATE_VALID
        || sg_query_buffer_state(lights->staging) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "beams: the GPU refused a buffer of %zu bytes for %u slots\n", BOXES_BYTES,
                (unsigned)MORK_LIGHT_SLOTS);
        return false;
    }
    return true;
}

bool beams_upload(BeamLights *lights, MorkCore *core, uint64_t changed)
{
    MorkBeams beams;
    MorkResult got = mork_core_beams(core, &beams);
    if (got != MorkResult_Ok) {
        fprintf(stderr, "beams: the core gave an error for its beams (result %u)\n", (unsigned)got);
        return false;
    }
    /* Every write to the staging buffer before the first copy from it in the frame. */
    uint64_t copied = changed & beams.live;
    for (uint32_t slot = 0; slot < MORK_LIGHT_SLOTS; slot++) {
        if ((copied >> slot & 1) != 0) {
            sg_write_buffer_transient(&(sg_write_buffer_desc){
                .src = { .data = { beams.beams[slot].words, BOX_BYTES } },
                .dst = { .buffer = lights->staging, .offset = slot * BOX_BYTES },
                .size = BOX_BYTES,
            });
        }
    }
    for (uint32_t slot = 0; slot < MORK_LIGHT_SLOTS; slot++) {
        if ((copied >> slot & 1) != 0) {
            sg_copy_buffer_to_buffer(&(sg_copy_buffer_to_buffer_desc){
                .src = { .buffer = lights->staging, .offset = slot * BOX_BYTES },
                .dst = { .buffer = lights->boxes, .offset = slot * BOX_BYTES },
                .size = BOX_BYTES,
            });
        }
    }
    memcpy(lights->beams, beams.beams, sizeof lights->beams);
    lights->live = beams.live;
    return true;
}

BeamUniforms beams_seen(const BeamLights *lights, const Camera *camera, float aspect)
{
    BeamUniforms seen = {};
    if (lights->live == 0) {
        return seen;
    }
    const MorkPosition *eye = &camera->eye;
    Frustum frustum;
    camera_frustum(camera, aspect, &frustum);
    int32_t count = 0;
    for (uint32_t slot = 0; slot < MORK_LIGHT_SLOTS; slot++) {
        const MorkBeam *beam = &lights->beams[slot];
        if ((lights->live >> slot & 1) == 0) {
            continue;
        }
        float low[3], high[3];
        int32_t frame[3], origin[3];
        for (int axis = 0; axis < 3; axis++) {
            /* Within the server's interest of the camera's chunk, so small, as is the box's corner
               from the eye's chunk. */
            int64_t from_chunk = ((int64_t)beam->frame[axis] - (int64_t)eye->chunk[axis]) * MORK_CHUNK_EDGE_VOXELS;
            int64_t from_frame = (int64_t)beam->origin[axis] - (int64_t)beam->frame[axis] * MORK_CHUNK_EDGE_VOXELS;
            frame[axis] = (int32_t)from_chunk;
            origin[axis] = (int32_t)from_frame;
            low[axis] = (float)(from_chunk + from_frame) * VOXEL_METRES - eye->offset[axis];
            high[axis] = (float)(from_chunk + from_frame + MORK_BEAM_BOX_SIDE) * VOXEL_METRES - eye->offset[axis];
        }
        if (!frustum_may_see(&frustum, low, high)) {
            continue;
        }
        memcpy(seen.eye[count], beam->eye, sizeof beam->eye);
        seen.eye[count][3] = (float)beam->level;
        memcpy(seen.look[count], beam->look, sizeof beam->look);
        seen.look[count][3] = beam->cos_half_angle;
        memcpy(seen.frame[count], frame, sizeof frame);
        seen.frame[count][3] = (int32_t)slot;
        memcpy(seen.origin[count], origin, sizeof origin);
        memcpy(seen.colour[count], beam->colour, sizeof beam->colour);
        seen.colour[count][3] = beam->range;
        count++;
    }
    seen.count[0] = count;
    return seen;
}
