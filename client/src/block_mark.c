#include "block_mark.h"

#include <string.h>

constexpr float VOXEL_METRES = (float)MORK_CHUNK_EDGE_METRES / (float)MORK_CHUNK_EDGE_VOXELS;

/* The mark is its block drawn at this much of its size about the eye. Each point of it stays at the same
   place in the picture, so that no neighbour of the block covers an edge of it, and comes nearer than the
   block's own surface by far more than the depth test tells apart. */
constexpr float NEARER = 0.999f;

/* Whether the eye, from which `corner` is told, is in the box of `extent` metres with its low corner there. An eye
   on a side is in the box above that side, as a voxel holds its low sides only. */
static bool eye_within(const float corner[static 3], const float extent[static 3])
{
    for (int axis = 0; axis < 3; axis++) {
        if (corner[axis] > 0.0f || corner[axis] + extent[axis] <= 0.0f) {
            return false;
        }
    }
    return true;
}

bool block_mark_of(const MorkCrosshair *crosshair, const MorkAim *aim, const Camera *camera, float aspect,
                   BlockMark *out)
{
    const MorkBlockMark *look = &crosshair->block_mark;
    if (!aim->hits || !crosshair->shown || !look->shown) {
        return false;
    }
    for (int axis = 0; axis < 3; axis++) {
        if (aim->mark_high[axis] < aim->mark_low[axis]) {
            return false;
        }
    }
    *out = (BlockMark){};
    camera_view_projection(camera, aspect, out->placement.view_proj);
    const MorkPosition *eye = &camera->eye;
    for (int axis = 0; axis < 3; axis++) {
        /* Whole voxels from the eye's chunk first, which are few, so that nothing is rounded however far
           from the world's origin the two are. */
        int64_t low = (int64_t)aim->hit[axis] + (int64_t)aim->mark_low[axis]
                    - (int64_t)eye->chunk[axis] * MORK_CHUNK_EDGE_VOXELS;
        int64_t span = (int64_t)aim->mark_high[axis] - (int64_t)aim->mark_low[axis] + 1;
        out->placement.corner[axis] = ((float)low * VOXEL_METRES - eye->offset[axis]) * NEARER;
        out->placement.extent[axis] = (float)span * VOXEL_METRES * NEARER;
        out->shade.side[axis] = (float)aim->side[axis];
    }
    /* From within the box, which a player flying through the ground is, only the backs of its sides are seen,
       which are not drawn. The same box told from its high corner with negated extents is turned inside
       out, so its sides face the eye; none of them is the one aimed at. */
    if (eye_within(out->placement.corner, out->placement.extent)) {
        for (int axis = 0; axis < 3; axis++) {
            out->placement.corner[axis] += out->placement.extent[axis];
            out->placement.extent[axis] = -out->placement.extent[axis];
            out->shade.side[axis] = 0.0f;
        }
    }
    out->shade.side[3] = look->outline_px;
    memcpy(out->shade.outline, look->outline, sizeof look->outline);
    memcpy(out->shade.tint, look->side, sizeof look->side);
    out->over_ground = aim->mark_over != 0;
    return true;
}
