#include "carried.h"

#include "capture.h"

#include <stdio.h>
#include <string.h>

static_assert(MORK_CARRIED_LIGHT_BYTES % 4 == 0, "a slot is a whole number of the shaders' words");
static_assert(MORK_LIGHT_SLOTS <= 64, "a slot is a bit of the live mask");
static_assert(MORK_COARSE_LEVELS == 2, "CARRIED_GLSL's POOLED_SIDES and POOLED_AT hold a copy for each coarse step");
static_assert(MORK_POOLED_EDGE_1 == 2 && MORK_POOLED_EDGE_2 == 4,
              "a step's cells are 1 << step voxels, as terrain's `>> coarse` takes them, and the first's are the "
              "packed grid's blocks");
static_assert(MORK_CHUNK_EDGE_VOXELS % MORK_POOLED_EDGE_2 == 0,
              "cells start at every chunk's corner, so shifting voxels counted from the camera's chunk floors as the "
              "world's do");

constexpr size_t SLOT_BYTES = MORK_CARRIED_LIGHT_BYTES;
constexpr size_t GRIDS_BYTES = (size_t)MORK_LIGHT_SLOTS * SLOT_BYTES;
constexpr float VOXEL_METRES = (float)MORK_CHUNK_EDGE_METRES / (float)MORK_CHUNK_EDGE_VOXELS;

const char *carried_shader(char *out, size_t capacity, const char *before, const char *after)
{
    int written = snprintf(out, capacity, "%s%s%s", before, CARRIED_GLSL, after);
    if (written < 0 || (size_t)written >= capacity) {
        fprintf(stderr, "carried lights: a shader's source is past its %zu bytes\n", capacity);
        return nullptr;
    }
    return out;
}

bool carried_init(CarriedLights *lights)
{
    memset(lights, 0, sizeof *lights);
    lights->grids = sg_make_buffer(&(sg_buffer_desc){
        .usage = { .storage_buffer = true, .copy_dst = true },
        .size = GRIDS_BYTES,
        .label = "carried light grids",
    });
    lights->staging = sg_make_buffer(&(sg_buffer_desc){
        .usage = { .staging_buffer = true, .write_transient = true, .copy_src = true },
        .size = GRIDS_BYTES,
        .label = "carried light grids staging",
    });
    lights->grids_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = lights->grids });
    if (sg_query_buffer_state(lights->grids) != SG_RESOURCESTATE_VALID
        || sg_query_buffer_state(lights->staging) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "carried lights: the GPU refused a buffer of %zu bytes for %u slots\n", GRIDS_BYTES,
                (unsigned)MORK_LIGHT_SLOTS);
        return false;
    }
    return true;
}

bool carried_upload(CarriedLights *lights, BeamLights *beams, MorkCore *core)
{
    MorkLightSlots slots;
    MorkResult got = mork_core_light_slots(core, &slots);
    if (got != MorkResult_Ok) {
        fprintf(stderr, "carried lights: the core gave an error for its slots (result %u)\n", (unsigned)got);
        return false;
    }
    capture_lights(&slots);
    /* A slot withdrawn is only left out; a slot published is copied, every write to the staging
       buffer before the first copy from it in the frame. */
    uint64_t copied = slots.changed & slots.live;
    for (uint32_t slot = 0; slot < MORK_LIGHT_SLOTS; slot++) {
        if ((copied >> slot & 1) != 0) {
            sg_write_buffer_transient(&(sg_write_buffer_desc){
                .src = { .data = { slots.slots[slot].bytes, SLOT_BYTES } },
                .dst = { .buffer = lights->staging, .offset = slot * SLOT_BYTES },
                .size = SLOT_BYTES,
            });
        }
    }
    for (uint32_t slot = 0; slot < MORK_LIGHT_SLOTS; slot++) {
        if ((copied >> slot & 1) != 0) {
            sg_copy_buffer_to_buffer(&(sg_copy_buffer_to_buffer_desc){
                .src = { .buffer = lights->staging, .offset = slot * SLOT_BYTES },
                .dst = { .buffer = lights->grids, .offset = slot * SLOT_BYTES },
                .size = SLOT_BYTES,
            });
            memcpy(lights->corners[slot], slots.slots[slot].corner, sizeof lights->corners[slot]);
            memcpy(lights->colours[slot], slots.slots[slot].colour, sizeof lights->colours[slot]);
            carried_reach(slots.slots[slot].bytes, slots.slots[slot].corner, lights->reach[slot]);
        }
    }
    lights->live = slots.live;
    if (!beams_upload(beams, core, slots.changed)) {
        return false;
    }
    MorkResult taken = mork_core_light_slots_taken(core, slots.sequence);
    if (taken != MorkResult_Ok) {
        fprintf(stderr, "carried lights: the core gave an error for the slots' taking (result %u)\n",
                (unsigned)taken);
        return false;
    }
    return true;
}

void carried_reach(const uint8_t *bytes, const int32_t corner[3], int32_t reach[8])
{
    constexpr int32_t SIDE = MORK_CARRIED_GRID_SIDE;
    constexpr int32_t CENTRE = MORK_CARRIED_GRID_SIDE / 2;
    constexpr int32_t BLOCKS = MORK_POOLED_SIDE_1;
    int32_t low[3] = { SIDE, SIDE, SIDE }, high[3] = {}, radius = -1, peak = 0;
    for (int32_t y = 0; y < BLOCKS; y++) {
        for (int32_t z = 0; z < BLOCKS; z++) {
            for (int32_t x = 0; x < BLOCKS; x++) {
                const uint8_t *block = bytes + (size_t)4 * (size_t)(x + BLOCKS * (z + BLOCKS * y));
                for (int32_t in = 0; in < 8; in++) {
                    int32_t level = block[in >> 1] >> 4 * (in & 1) & 15;
                    if (level == 0) {
                        continue;
                    }
                    /* Blocks start at the world's even voxels, so the first is a voxel before an odd corner. */
                    int32_t at[3] = { 2 * x + (in & 1) - (corner[0] & 1), 2 * y + (in >> 2) - (corner[1] & 1),
                                      2 * z + (in >> 1 & 1) - (corner[2] & 1) };
                    int32_t along = 0;
                    for (int axis = 0; axis < 3; axis++) {
                        low[axis] = at[axis] < low[axis] ? at[axis] : low[axis];
                        high[axis] = at[axis] + 1 > high[axis] ? at[axis] + 1 : high[axis];
                        along += at[axis] > CENTRE ? at[axis] - CENTRE : CENTRE - at[axis];
                    }
                    radius = along > radius ? along : radius;
                    peak = level + along > peak ? level + along : peak;
                }
            }
        }
    }
    memcpy(reach, low, sizeof low);
    memcpy(reach + 3, high, sizeof high);
    reach[6] = radius;
    reach[7] = peak;
}

/* Whether listed light `a` goes after `b`: by colour, red then green then blue. */
static bool listed_after(const CarriedUniforms *seen, int32_t a, int32_t b)
{
    for (int channel = 0; channel < 3; channel++) {
        if (seen->colour[a][channel] != seen->colour[b][channel]) {
            return seen->colour[a][channel] > seen->colour[b][channel];
        }
    }
    return false;
}

static void listed_swap(CarriedUniforms *seen, int32_t a, int32_t b)
{
    int32_t at[4];
    float colour[4], reach[4];
    memcpy(at, seen->at[a], sizeof at);
    memcpy(colour, seen->colour[a], sizeof colour);
    memcpy(reach, seen->reach[a], sizeof reach);
    memcpy(seen->at[a], seen->at[b], sizeof at);
    memcpy(seen->colour[a], seen->colour[b], sizeof colour);
    memcpy(seen->reach[a], seen->reach[b], sizeof reach);
    memcpy(seen->at[b], at, sizeof at);
    memcpy(seen->colour[b], colour, sizeof colour);
    memcpy(seen->reach[b], reach, sizeof reach);
}

CarriedUniforms carried_seen(const CarriedLights *lights, const Camera *camera, float aspect)
{
    CarriedUniforms seen = {};
    const MorkPosition *eye = &camera->eye;
    for (int axis = 0; axis < 3; axis++) {
        seen.eye[axis] = eye->offset[axis] / VOXEL_METRES;
    }
    if (lights->live == 0) {
        return seen;
    }
    Frustum frustum;
    camera_frustum(camera, aspect, &frustum);
    int32_t count = 0;
    for (uint32_t slot = 0; slot < MORK_LIGHT_SLOTS; slot++) {
        /* A light that lights nothing is never listed. */
        const int32_t *reach = lights->reach[slot];
        if ((lights->live >> slot & 1) == 0 || reach[6] < 0) {
            continue;
        }
        float low[3], high[3];
        int32_t at[3];
        for (int axis = 0; axis < 3; axis++) {
            /* Within the server's interest of the camera's chunk, so small, wherever the world's
               voxels are numbered from. */
            int64_t from_chunk =
                (int64_t)lights->corners[slot][axis] - (int64_t)eye->chunk[axis] * MORK_CHUNK_EDGE_VOXELS;
            at[axis] = (int32_t)from_chunk;
            /* A coarse face reads a cell of the coarsest pooled copy, which reaches past the lit box
               by less than a cell. */
            low[axis] = (float)(from_chunk + reach[axis] - MORK_POOLED_EDGE_2) * VOXEL_METRES - eye->offset[axis];
            high[axis] = (float)(from_chunk + reach[3 + axis] + MORK_POOLED_EDGE_2) * VOXEL_METRES - eye->offset[axis];
        }
        if (!frustum_may_see(&frustum, low, high)) {
            continue;
        }
        memcpy(seen.at[count], at, sizeof at);
        seen.at[count][3] = (int32_t)slot;
        memcpy(seen.colour[count], lights->colours[slot], sizeof lights->colours[slot]);
        for (int axis = 0; axis < 3; axis++) {
            seen.reach[count][axis] = (float)(at[axis] + MORK_CARRIED_GRID_SIDE / 2) + 0.5f;
        }
        seen.reach[count][3] = (float)reach[6];
        seen.colour[count][3] = (float)reach[7];
        count++;
    }
    /* Lights of one colour next to one another, so that the shaders gather each colour once, at its
       brightest level, as gathering each light would. */
    for (int32_t i = 1; i < count; i++) {
        for (int32_t j = i; j > 0 && listed_after(&seen, j - 1, j); j--) {
            listed_swap(&seen, j - 1, j);
        }
    }
    seen.count[0] = count;
    return seen;
}
