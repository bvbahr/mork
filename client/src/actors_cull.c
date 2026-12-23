#include "actors_cull.h"

#include <math.h>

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
