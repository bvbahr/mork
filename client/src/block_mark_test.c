#include "block_mark.h"

#include <inttypes.h>
#include <math.h>

#include "test_check.h"
#include "unit_test.h"

constexpr float EDGE = 0.5f;
/* What a mark's place may be off by, in metres: far less than a voxel. */
constexpr float NEAR_ENOUGH = 0.01f;

static const MorkCrosshair SHOWN = {
    .shown = 1,
    .block_mark = {
        .shown = 1,
        .outline = { 0.1f, 0.2f, 0.3f, 0.4f },
        .outline_px = 3.0f,
        .side = { 0.5f, 0.6f, 0.7f, 0.8f },
    },
};

static Camera camera_at(const MorkPosition *eye)
{
    return (Camera){ .eye = *eye, .forward = { 0, 0, 1 }, .fov_y = 1.2f, .near = 0.05f, .far = 64.0f };
}

/* Where `hit`'s mark lies for an eye at `eye`: its low corner from the eye is `wanted`. */
static void check_place(const char *what, const MorkPosition *eye, const int32_t hit[3], const float wanted[3])
{
    MorkAim aim = { .hits = 1, .hit = { hit[0], hit[1], hit[2] }, .side = { 0, 1, 0 } };
    Camera camera = camera_at(eye);
    BlockMark mark = {};
    bool drawn = block_mark_of(&SHOWN, &aim, &camera, 1.5f, &mark);
    const float *corner = mark.placement.corner;
    const float *extent = mark.placement.extent;
    /* The voxel itself, seen from the eye: smaller, and nearer by as much, so not at the depth of its sides. */
    float nearer = extent[0] / EDGE;
    bool placed = drawn && !mark.over_ground && nearer < 1.0f && nearer > 1.0f - NEAR_ENOUGH;
    for (int axis = 0; axis < 3; axis++) {
        placed = placed && fabsf(extent[axis] - EDGE * nearer) < 1e-5f
              && fabsf(corner[axis] - wanted[axis] * nearer) < 1e-5f;
    }
    check(placed, "%s: the mark is on the voxel aimed at: its corner at (%g, %g, %g), %g wide, for (%g, %g, %g)",
          what, (double)corner[0], (double)corner[1], (double)corner[2], (double)extent[0], (double)wanted[0],
          (double)wanted[1], (double)wanted[2]);
}

static void check_places(void)
{
    check_place("in the eye's chunk", &(MorkPosition){ .offset = { 1.0f, 2.0f, 3.0f } }, (int32_t[]){ 4, 5, 6 },
                (float[]){ 1.0f, 0.5f, 0.0f });
    check_place("across a chunk's border", &(MorkPosition){ .offset = { 7.75f, 0.25f, 7.75f } },
                (int32_t[]){ 16, -1, 16 }, (float[]){ 0.25f, -0.75f, 0.25f });
    check_place("from a chunk below 0 into the one above", &(MorkPosition){ .chunk = { -1, -1, -1 },
                .offset = { 7.75f, 7.75f, 7.75f } }, (int32_t[]){ 0, -1, 1 }, (float[]){ 0.25f, -0.25f, 0.75f });
    /* Two thousand million voxels out, where a float tells no two neighbours apart. */
    constexpr int32_t FAR_CHUNK = 125000000;
    check_place("far from the origin", &(MorkPosition){ .chunk = { FAR_CHUNK, 0, -FAR_CHUNK },
                .offset = { 7.75f, 1.0f, 0.25f } },
                (int32_t[]){ FAR_CHUNK * MORK_CHUNK_EDGE_VOXELS + 17, 3, -FAR_CHUNK * MORK_CHUNK_EDGE_VOXELS - 3 },
                (float[]){ 0.75f, 0.5f, -1.75f });
}

/* The side aimed at, looked at straight, is in the middle of the picture. */
static void check_seen(void)
{
    MorkPosition eye = { .chunk = { 7, -3, 11 }, .offset = { 7.75f, 4.25f, 7.0f } };
    MorkAim aim = {
        .hits = 1,
        .hit = { 7 * MORK_CHUNK_EDGE_VOXELS + 15, -3 * MORK_CHUNK_EDGE_VOXELS + 8, 12 * MORK_CHUNK_EDGE_VOXELS + 2 },
        .side = { 0, 0, -1 },
    };
    Camera camera = camera_at(&eye);
    BlockMark mark = {};
    bool drawn = block_mark_of(&SHOWN, &aim, &camera, 1.5f, &mark);
    const BlockMarkPlacement *at = &mark.placement;
    const float middle[4] = {
        at->corner[0] + at->extent[0] * 0.5f,
        at->corner[1] + at->extent[1] * 0.5f,
        at->corner[2],
        1.0f,
    };
    float clip[4] = {};
    for (int row = 0; row < 4; row++) {
        for (int column = 0; column < 4; column++) {
            clip[row] += at->view_proj[column * 4 + row] * middle[column];
        }
    }
    check(drawn && clip[3] > 0.0f && fabsf(clip[0]) < NEAR_ENOUGH && fabsf(clip[1]) < NEAR_ENOUGH,
          "the side looked at straight is drawn in the middle: at (%g, %g) of %g", (double)clip[0], (double)clip[1],
          (double)clip[3]);
}

/* How much of a side's front the eye sees: above 0 when the corners the vertex stage gives the side's first
   triangle (block_mark_render.c) go round counterclockwise from the eye, as the pipeline draws. */
static float facing(const float corner[4], const float extent[4], int axis, bool high)
{
    const float ACROSS[3][2] = { { 0, 0 }, { 1, 0 }, { 1, 1 } };
    float at[3][3];
    for (int i = 0; i < 3; i++) {
        float place[3];
        place[axis] = high ? 1.0f : 0.0f;
        place[(axis + 1) % 3] = ACROSS[i][high ? 0 : 1];
        place[(axis + 2) % 3] = ACROSS[i][high ? 1 : 0];
        for (int part = 0; part < 3; part++) {
            at[i][part] = corner[part] + place[part] * extent[part];
        }
    }
    float seen = 0.0f;
    for (int part = 0; part < 3; part++) {
        int next = (part + 1) % 3, last = (part + 2) % 3;
        float normal = (at[1][next] - at[0][next]) * (at[2][last] - at[0][last])
                     - (at[1][last] - at[0][last]) * (at[2][next] - at[0][next]);
        seen -= normal * at[0][part];
    }
    return seen;
}

/* The mark of the voxel at 4, 5, 6 of the origin's chunk for an eye at `eye`, in metres: how many of its sides
   face the eye, and whether one is tinted. */
static void check_facing(const char *what, const float eye[3], int sides, bool tinted)
{
    MorkAim aim = { .hits = 1, .hit = { 4, 5, 6 }, .side = { 0, 1, 0 } };
    Camera camera = camera_at(&(MorkPosition){ .offset = { eye[0], eye[1], eye[2] } });
    BlockMark mark = {};
    bool drawn = block_mark_of(&SHOWN, &aim, &camera, 1.5f, &mark);
    int faced = 0;
    for (int side = 0; side < 6; side++) {
        faced += facing(mark.placement.corner, mark.placement.extent, side / 2, side % 2 == 1) > 0.0f ? 1 : 0;
    }
    check(drawn && faced == sides, "%s: %d of the block's sides face the eye, for %d", what, faced, sides);
    const float *side = mark.shade.side;
    check((side[0] != 0.0f || side[1] != 0.0f || side[2] != 0.0f) == tinted && side[3] == SHOWN.block_mark.outline_px,
          "%s: the side tinted is (%g, %g, %g), the outline %g wide", what, (double)side[0], (double)side[1],
          (double)side[2], (double)side[3]);
    /* The cube keeps its place whichever corner tells it. */
    const float LOW[3] = { 2.0f, 2.5f, 3.0f };
    const float *corner = mark.placement.corner;
    const float *extent = mark.placement.extent;
    float nearer = fabsf(extent[0]) / EDGE;
    bool placed = nearer < 1.0f && nearer > 1.0f - NEAR_ENOUGH;
    for (int axis = 0; axis < 3; axis++) {
        float low = fminf(corner[axis], corner[axis] + extent[axis]);
        placed = placed && fabsf(fabsf(extent[axis]) - EDGE * nearer) < 1e-5f
              && fabsf(low - (LOW[axis] - eye[axis]) * nearer) < 1e-5f;
    }
    check(placed, "%s: the mark is on the block", what);
}

static void check_inside(void)
{
    check_facing("above the block", (float[]){ 2.25f, 4.0f, 3.25f }, 1, true);
    check_facing("off one of its corners", (float[]){ 1.0f, 4.0f, 5.0f }, 3, true);
    check_facing("just over its top", (float[]){ 2.25f, 3.001f, 3.25f }, 1, true);
    check_facing("just beside it", (float[]){ 1.999f, 2.75f, 3.25f }, 1, true);
    check_facing("on its low corner, which it holds", (float[]){ 2.0f, 2.5f, 3.0f }, 3, false);
    check_facing("in the block", (float[]){ 2.25f, 2.75f, 3.25f }, 6, false);
    check_facing("in a corner of the block", (float[]){ 2.001f, 2.999f, 3.001f }, 6, false);
}

/* A faceted slope dig expands over the block and its owned slivers and draws over intervening ground. */
static void check_expanded_box(void)
{
    MorkPosition eye = { .offset = { 1.0f, 2.0f, 3.0f } };
    MorkAim aim = {
        .hits = 1,
        .hit = { 4, 5, 6 },
        .side = { 0, 1, 0 },
        .mark_low = { 0, -1, 0 },
        .mark_high = { 1, 0, 0 },
        .mark_over = 1,
    };
    Camera camera = camera_at(&eye);
    BlockMark mark = {};
    bool drawn = block_mark_of(&SHOWN, &aim, &camera, 1.5f, &mark);
    float nearer = mark.placement.extent[2] / EDGE;
    check(drawn && mark.over_ground && nearer < 1.0f && nearer > 1.0f - NEAR_ENOUGH,
          "expanded mark draws over ground with nearer=%g", (double)nearer);
    /* Low corner is hit + (0, -1, 0) = (4, 4, 6) -> metres (2.0, 2.0, 3.0), relative to eye (1.0, 0.0, 0.0).
       Spans are (2, 2, 1) voxels -> (1.0, 1.0, 0.5) metres. */
    const float wanted_corner[3] = { 1.0f, 0.0f, 0.0f };
    const float wanted_extent[3] = { 1.0f, 1.0f, 0.5f };
    for (int axis = 0; axis < 3; axis++) {
        check(fabsf(mark.placement.corner[axis] - wanted_corner[axis] * nearer) < 1e-5f
              && fabsf(mark.placement.extent[axis] - wanted_extent[axis] * nearer) < 1e-5f,
              "expanded axis %d: corner=%g extent=%g", axis, (double)mark.placement.corner[axis],
              (double)mark.placement.extent[axis]);
    }
    /* Eye inside the expanded box flips all three extents inside out. */
    MorkPosition inside_eye = { .offset = { 2.75f, 2.25f, 3.25f } };
    Camera inside_cam = camera_at(&inside_eye);
    BlockMark inside_mark = {};
    check(block_mark_of(&SHOWN, &aim, &inside_cam, 1.5f, &inside_mark), "eye inside expanded box still draws");
    int faced = 0;
    for (int side = 0; side < 6; side++) {
        faced += facing(inside_mark.placement.corner, inside_mark.placement.extent, side / 2, side % 2 == 1) > 0.0f
               ? 1
               : 0;
    }
    check(faced == 6 && inside_mark.placement.extent[0] < 0.0f && inside_mark.placement.extent[1] < 0.0f
          && inside_mark.placement.extent[2] < 0.0f,
          "eye inside expanded box turns all 6 faces inward: faced=%d", faced);
}

static void check_look(void)
{
    const int32_t SIDES[][3] = { { 1, 0, 0 }, { -1, 0, 0 }, { 0, 1, 0 }, { 0, -1, 0 }, { 0, 0, 1 }, { 0, 0, -1 },
                                { 0, 0, 0 } };
    Camera camera = camera_at(&(MorkPosition){});
    for (size_t i = 0; i < sizeof SIDES / sizeof *SIDES; i++) {
        const int32_t *side = SIDES[i];
        MorkAim aim = { .hits = 1, .hit = { 0, 0, 4 }, .side = { side[0], side[1], side[2] } };
        BlockMark mark = {};
        bool drawn = block_mark_of(&SHOWN, &aim, &camera, 1.5f, &mark);
        const float *marked = mark.shade.side;
        check(drawn && marked[0] == (float)side[0] && marked[1] == (float)side[1] && marked[2] == (float)side[2],
              "the side marked is the aim's, (%" PRId32 ", %" PRId32 ", %" PRId32 ")", side[0], side[1], side[2]);
        const MorkBlockMark *look = &SHOWN.block_mark;
        bool coloured = marked[3] == look->outline_px;
        for (int part = 0; part < 4; part++) {
            coloured = coloured && mark.shade.outline[part] == look->outline[part]
                    && mark.shade.tint[part] == look->side[part];
        }
        check(coloured, "the mark's colours and width are the look's");
    }
}

static void check_absent(void)
{
    Camera camera = camera_at(&(MorkPosition){});
    MorkAim aim = { .hits = 1, .hit = { 0, 0, 4 }, .side = { 0, 0, -1 } }, none = {};
    MorkAim refused = {
        .hits = 1,
        .hit = { 0, 0, 4 },
        .side = { 0, 0, -1 },
        .mark_low = { 1, 1, 1 },
        .mark_high = { 0, 0, 0 },
    };
    MorkAim one_axis_empty = {
        .hits = 1,
        .hit = { 0, 0, 4 },
        .side = { 0, 0, -1 },
        .mark_low = { 0, 1, 0 },
        .mark_high = { 0, 0, 0 },
    };
    MorkCrosshair off = SHOWN, unmarked = SHOWN;
    off.shown = 0;
    unmarked.block_mark.shown = 0;
    BlockMark mark;
    check(!block_mark_of(&SHOWN, &none, &camera, 1.5f, &mark), "an aim that holds nothing has no mark");
    check(!block_mark_of(&SHOWN, &refused, &camera, 1.5f, &mark), "a refused dig has no mark");
    check(!block_mark_of(&SHOWN, &one_axis_empty, &camera, 1.5f, &mark), "an empty mark range on any axis draws nothing");
    check(!block_mark_of(&off, &aim, &camera, 1.5f, &mark), "a crosshair that is not shown has no mark");
    check(!block_mark_of(&unmarked, &aim, &camera, 1.5f, &mark), "a mark the look turns off is not drawn");
}

void block_mark_checks(void)
{
    check_places();
    check_seen();
    check_inside();
    check_expanded_box();
    check_look();
    check_absent();
}
