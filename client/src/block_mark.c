#include "block_mark.h"

#include <string.h>

constexpr float VOXEL_METRES = (float)MORK_CHUNK_EDGE_METRES / (float)MORK_CHUNK_EDGE_VOXELS;

/* The mark is its block drawn at this much of its size about the eye. Each point of it stays at the same
   place in the picture, so that no neighbour of the block covers an edge of it, and comes nearer than the
   block's own surface by far more than the depth test tells apart. */
constexpr float NEARER = 0.999f;

/* Whether the eye is in what `at` frames. An eye on a side is outside it on the high sides, as a voxel holds its
   low sides only. */
static bool eye_within(const BlockMarkPlacement *at)
{
    float height = at->size[1] - (at->corner[0] * at->lean[0] / at->size[0] + at->corner[2] * at->lean[1] / at->size[2]);
    const float size[3] = { at->size[0], height, at->size[2] };
    for (int axis = 0; axis < 3; axis++) {
        if (at->corner[axis] > 0.0f || at->corner[axis] + size[axis] <= 0.0f) {
            return false;
        }
    }
    return true;
}

bool block_mark_of(const MorkCrosshair *crosshair, const MorkAim *aim, const Camera *camera, float aspect,
                   BlockMark *out)
{
    const MorkBlockMark *look = &crosshair->block_mark;
    if (!aim->marks || !crosshair->shown || !look->shown) {
        return false;
    }
    *out = (BlockMark){};
    camera_view_projection(camera, aspect, out->placement.view_proj);
    const MorkPosition *eye = &camera->eye;
    for (int axis = 0; axis < 3; axis++) {
        /* Whole voxels from the eye's chunk first, which are few, so that nothing is rounded however far
           from the world's origin the two are. */
        int64_t from_chunk = (int64_t)aim->mark[axis] - (int64_t)eye->chunk[axis] * MORK_CHUNK_EDGE_VOXELS;
        float from_eye = (float)from_chunk * VOXEL_METRES + aim->mark_low[axis] - eye->offset[axis];
        out->placement.corner[axis] = from_eye * NEARER;
        out->placement.size[axis] = aim->mark_size[axis] * NEARER;
        out->shade.side[axis] = (float)aim->side[axis];
    }
    out->placement.lean[0] = aim->mark_lean[0] * NEARER;
    out->placement.lean[1] = aim->mark_lean[1] * NEARER;
    out->placement.corner[3] = 1.0f;
    /* From within the block, which a player flying through the ground is, only the backs of its sides are seen,
       which are not drawn. The same box with every corner changed for the one across from it is turned inside out,
       so its sides face the eye; none of them is the one aimed at. */
    if (eye_within(&out->placement)) {
        memset(out->shade.side, 0, sizeof out->shade.side);
        out->placement.corner[3] = -1.0f;
    }
    out->shade.side[3] = look->outline_px;
    memcpy(out->shade.outline, look->outline, sizeof look->outline);
    memcpy(out->shade.tint, look->side, sizeof look->side);
    out->over_ground = aim->mark_over != 0;
    return true;
}
