#include "actors_cull.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

/* Added to a box's every side, for the rounding between this arithmetic and the vertex stage's. */
constexpr float MARGIN_METRES = 0.05f;

void actors_cull_bone_spheres(const MorkActorVertex *const meshes[], const uint32_t counts[], uint32_t levels,
                              uint32_t bones, ActorSphere out[])
{
    for (uint32_t bone = 0; bone < bones; bone++) {
        float low[3] = { INFINITY, INFINITY, INFINITY };
        float high[3] = { -INFINITY, -INFINITY, -INFINITY };
        for (uint32_t level = 0; level < levels; level++) {
            for (uint32_t v = 0; v < counts[level]; v++) {
                const MorkActorVertex *vertex = &meshes[level][v];
                if (vertex->bone != bone) {
                    continue;
                }
                for (int axis = 0; axis < 3; axis++) {
                    low[axis] = fminf(low[axis], vertex->position[axis]);
                    high[axis] = fmaxf(high[axis], vertex->position[axis]);
                }
            }
        }
        ActorSphere *sphere = &out[bone];
        *sphere = (ActorSphere){ .radius = -1.0f };
        if (low[0] > high[0]) {
            continue;
        }
        for (int axis = 0; axis < 3; axis++) {
            sphere->centre[axis] = 0.5f * (low[axis] + high[axis]);
        }
        float furthest = 0.0f;
        for (uint32_t level = 0; level < levels; level++) {
            for (uint32_t v = 0; v < counts[level]; v++) {
                const MorkActorVertex *vertex = &meshes[level][v];
                if (vertex->bone != bone) {
                    continue;
                }
                float x = vertex->position[0] - sphere->centre[0];
                float y = vertex->position[1] - sphere->centre[1];
                float z = vertex->position[2] - sphere->centre[2];
                furthest = fmaxf(furthest, x * x + y * y + z * z);
            }
        }
        sphere->radius = sqrtf(furthest);
    }
}

MorkBounds actors_cull_box(const ActorSphere spheres[], uint32_t bones, const float palette_row[],
                         const MorkPlacement *placement)
{
    float c = cosf(placement->yaw), s = sinf(placement->yaw);
    const float *feet = placement->offset;
    /* The feet are within every body, and give a body with no vertex a box of its own. */
    MorkBounds box = { { feet[0], feet[1], feet[2] }, { feet[0], feet[1], feet[2] } };
    for (uint32_t bone = 0; bone < bones; bone++) {
        const ActorSphere *sphere = &spheres[bone];
        if (sphere->radius < 0.0f) {
            continue;
        }
        const float *rows = &palette_row[(size_t)bone * MORK_FLOATS_PER_BONE];
        float moved[3];
        for (int axis = 0; axis < 3; axis++) {
            const float *r = &rows[(size_t)axis * 4];
            moved[axis] = r[0] * sphere->centre[0] + r[1] * sphere->centre[1] + r[2] * sphere->centre[2] + r[3];
        }
        /* The vertex stage's yaw, over the point and over each row of the bone's linear part: a sphere
           under a linear map reaches along an axis its radius times the length of that map's row, which a
           bone collapsed to a point makes nothing. */
        float turned[3] = { c * moved[0] + s * moved[2], moved[1], -s * moved[0] + c * moved[2] };
        float reach[3] = { 0.0f, 0.0f, 0.0f };
        for (int column = 0; column < 3; column++) {
            float x = rows[column], y = rows[4 + column], z = rows[8 + column];
            float across = c * x + s * z, along = -s * x + c * z;
            reach[0] += across * across;
            reach[1] += y * y;
            reach[2] += along * along;
        }
        for (int axis = 0; axis < 3; axis++) {
            float centre = turned[axis] + feet[axis];
            float extent = sphere->radius * sqrtf(reach[axis]);
            box.low[axis] = fminf(box.low[axis], centre - extent);
            box.high[axis] = fmaxf(box.high[axis], centre + extent);
        }
    }
    for (int axis = 0; axis < 3; axis++) {
        box.low[axis] -= MARGIN_METRES;
        box.high[axis] += MARGIN_METRES;
    }
    return box;
}

void actors_cull_bone_middles(const ActorSphere spheres[], uint32_t bones, const float palette_row[],
                              const MorkPlacement *placement, float (*out)[3])
{
    float c = cosf(placement->yaw), s = sinf(placement->yaw);
    const float *feet = placement->offset;
    for (uint32_t bone = 0; bone < ACTOR_MIDDLES; bone++) {
        if (bone >= bones || spheres[bone].radius < 0.0f) {
            out[bone][0] = out[bone][1] = out[bone][2] = NAN;
            continue;
        }
        const float *rows = &palette_row[(size_t)bone * MORK_FLOATS_PER_BONE];
        float moved[3];
        for (int axis = 0; axis < 3; axis++) {
            const float *r = &rows[(size_t)axis * 4];
            moved[axis] = r[0] * spheres[bone].centre[0] + r[1] * spheres[bone].centre[1]
                          + r[2] * spheres[bone].centre[2] + r[3];
        }
        out[bone][0] = c * moved[0] + s * moved[2] + feet[0];
        out[bone][1] = moved[1] + feet[1];
        out[bone][2] = -s * moved[0] + c * moved[2] + feet[2];
    }
}

uint32_t actors_cull_compact(const Frustum *frustum, const MorkBounds boxes[], const MorkPlacement row_placements[],
                             const ActorInstance row_instances[], uint32_t first, uint32_t rows,
                             MorkPlacement placements[], ActorInstance instances[], uint32_t at)
{
    uint32_t seen = 0;
    for (uint32_t row = first; row < first + rows; row++) {
        if (!frustum_may_see(frustum, boxes[row].low, boxes[row].high)) {
            continue;
        }
        placements[at + seen] = row_placements[row];
        instances[at + seen] = row_instances[row];
        seen++;
    }
    return seen;
}

/* Whether the picture `view_projection` draws shows the point `at`: each of its clip coordinates lies within its w. */
static bool on_picture(const float view_projection[16], const float at[3])
{
    float clip[4];
    for (int row = 0; row < 4; row++) {
        clip[row] = view_projection[12 + row];
        for (int column = 0; column < 3; column++) {
            clip[row] += view_projection[column * 4 + row] * at[column];
        }
    }
    return fabsf(clip[0]) <= clip[3] && fabsf(clip[1]) <= clip[3] && fabsf(clip[2]) <= clip[3];
}

void actors_cull_mark_submitted(uint32_t row_submitted[], const ActorInstance seen_instances[], MorkKindRange range)
{
    for (uint32_t i = range.first_row; i < range.first_row + range.rows; i++) {
        row_submitted[seen_instances[i].row] = 1;
    }
}

uint32_t actors_cull_left_out(const float view_projection[16], const MorkPlacement row_placements[],
                              const uint32_t row_submitted[], uint32_t first, uint32_t rows)
{
    uint32_t left_out = 0;
    for (uint32_t row = first; row < first + rows; row++) {
        left_out += row_submitted[row] == 0 && on_picture(view_projection, row_placements[row].offset);
    }
    return left_out;
}

/* The arrays follow one another with no padding, so the slots' and the kinds' shares of a block add up to it. */
static_assert(alignof(ActorSphere) == alignof(float) && alignof(MorkBounds) == alignof(float)
                  && alignof(MorkPlacement) == alignof(float) && alignof(ActorInstance) == alignof(float)
                  && alignof(uint32_t) == alignof(float),
              "a store's arrays pack with no padding");

/* Places `count` of `array`'s elements at `at` in `block`, or only counts them when `block` is null. */
#define LAY(array, count)                                                                                              \
    do {                                                                                                               \
        if (block != nullptr) {                                                                                        \
            (array) = (void *)(block + at);                                                                            \
        }                                                                                                              \
        at += (size_t)(count) * sizeof *(array);                                                                       \
    } while (0)

/* Lays a store of `slots` and `kinds` in `block`, or measures it when `block` is null, and returns its bytes. */
static size_t lay(ActorsStore *store, unsigned char *block, uint32_t slots, uint32_t kinds, const uint32_t bones[])
{
    size_t at = 0;
    for (uint32_t kind = 0; kind < kinds; kind++) {
        LAY(store->spheres[kind], bones[kind]);
    }
    LAY(store->boxes, slots);
    LAY(store->row_placements, slots);
    LAY(store->row_instances, slots);
    LAY(store->row_submitted, slots);
    LAY(store->seen_placements, slots);
    LAY(store->seen_instances, slots);
    LAY(store->seen_bounds, slots);
    LAY(store->seen_proven, slots);
    LAY(store->seen_above, slots);
    LAY(store->row_middles, (size_t)slots * ACTOR_MIDDLES);
    LAY(store->seen_middles, (size_t)slots * ACTOR_MIDDLES);
    LAY(store->seen_shaded, slots);
    LAY(store->seen_first, slots);
    LAY(store->shade_words, (size_t)slots * MORK_LIGHT_SLOTS * ACTOR_SHADE_WORDS);
    return at;
}

#undef LAY

size_t actors_store_slot_bytes(void)
{
    ActorsStore measured = {};
    return lay(&measured, nullptr, 1, 0, nullptr);
}

size_t actors_store_kinds_bytes(uint32_t kinds, const uint32_t bones[])
{
    ActorsStore measured = {};
    return lay(&measured, nullptr, 0, kinds, bones);
}

bool actors_store_make(ActorsStore *store, uint32_t slots, uint32_t kinds, const uint32_t bones[])
{
    ActorsStore made = { .slots = slots, .kinds = kinds };
    made.bytes = lay(&made, nullptr, slots, kinds, bones);
    /* A store of no slot and no bone still is one. */
    made.block = calloc(1, made.bytes != 0 ? made.bytes : 1);
    if (made.block == nullptr) {
        return false;
    }
    memcpy(made.bones, bones, kinds * sizeof *bones);
    lay(&made, made.block, slots, kinds, bones);
    *store = made;
    return true;
}

void actors_store_free(ActorsStore *store)
{
    free(store->block);
    *store = (ActorsStore){};
}
