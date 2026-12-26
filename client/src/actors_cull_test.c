/* The actors' cull (unit_test.h): a body the view sees any of is never left out, by its bone spheres,
   its pose, its yaw and its feet, and the rows kept carry their own data. */

#include <math.h>
#include <string.h>

#include "actors_cull.h"
#include "test_check.h"
#include "unit_test.h"

constexpr float ASPECT = 16.0f / 9.0f;
constexpr float QUARTER_TURN = 1.57079632679f;
enum { BONE_FLOATS = MORK_FLOATS_PER_BONE };

/* A bone that leaves its vertices where the mesh has them, moved by `x`, `y`, `z`. */
static void moved_bone(float out[BONE_FLOATS], float x, float y, float z)
{
    const float rows[BONE_FLOATS] = { 1, 0, 0, x, 0, 1, 0, y, 0, 0, 1, z };
    memcpy(out, rows, sizeof rows);
}

static bool seen_at(const Frustum *frustum, float radius, float x, float y, float z)
{
    const ActorSphere sphere = { .radius = radius };
    float row[BONE_FLOATS];
    moved_bone(row, 0, 0, 0);
    MorkBounds box = actors_cull_box(&sphere, 1, row, &(MorkPlacement){ .offset = { x, y, z } });
    return frustum_may_see(frustum, box.low, box.high);
}

static void spheres_hold_every_level_s_vertices(void)
{
    const MorkActorVertex fine[] = { { .position = { 0, 0, 0 } }, { .position = { 2, 0, 0 } },
                                     { .position = { 5, 5, 5 }, .bone = 2 } };
    const MorkActorVertex coarse[] = { { .position = { -2, 0, 0 } } };
    const MorkActorVertex *const meshes[] = { fine, coarse };
    const uint32_t counts[] = { 3, 1 };
    ActorSphere spheres[3];
    actors_cull_bone_spheres(meshes, counts, 2, 3, spheres);
    check(spheres[0].centre[0] == 0.0f && spheres[0].radius == 2.0f, "a bone's sphere misses a level's vertex: %g %g",
          (double)spheres[0].centre[0], (double)spheres[0].radius);
    check(spheres[1].radius < 0.0f, "a bone with no vertex has a sphere");
    check(spheres[2].centre[1] == 5.0f && spheres[2].radius == 0.0f, "a lone vertex's sphere is not on it");
}

static void a_body_in_front_is_seen_and_one_behind_is_not(const Frustum *frustum)
{
    check(seen_at(frustum, 1.0f, 0, 0, 10), "a body in front is left out");
    check(!seen_at(frustum, 1.0f, 0, 0, -10), "a body behind the eye is kept");
    check(seen_at(frustum, 1.0f, 0, 0, 0), "a body around the eye is left out");
}

/* Each plane, from a point on it: a body centred well outside is kept while it reaches back over the
   plane and left out once it cannot. */
static void a_body_across_each_plane_is_seen(const Frustum *frustum)
{
    /* A point inside, from which each plane is met square on. */
    const float within[3] = { 0, 0, 20 };
    for (int plane = 0; plane < 6; plane++) {
        const float *p = frustum->planes[plane];
        float length = sqrtf(p[0] * p[0] + p[1] * p[1] + p[2] * p[2]);
        float from = (p[0] * within[0] + p[1] * within[1] + p[2] * within[2] + p[3]) / length;
        float outside[3];
        for (int axis = 0; axis < 3; axis++) {
            outside[axis] = within[axis] - (from + 2.0f) * p[axis] / length;
        }
        check(seen_at(frustum, 2.5f, outside[0], outside[1], outside[2]), "a body across plane %d is left out", plane);
        check(!seen_at(frustum, 0.2f, outside[0], outside[1], outside[2]), "a body outside plane %d is kept", plane);
    }
}

static void a_limb_reaches_into_view(const Frustum *frustum)
{
    const ActorSphere spheres[2] = { { .radius = 0.3f }, { .radius = 0.3f } };
    float row[2 * BONE_FLOATS];
    moved_bone(row, 0, 0, 0);
    /* The second bone stretched 3 m toward the body's +z. */
    moved_bone(&row[BONE_FLOATS], 0, 0, 3);
    /* A torso behind the eye, the limb in front of it. */
    MorkPlacement behind = { .offset = { 0, 0, -2 } };
    MorkBounds box = actors_cull_box(spheres, 2, row, &behind);
    check(frustum_may_see(frustum, box.low, box.high), "a limb stretched into view is left out");
    box = actors_cull_box(spheres, 1, row, &behind);
    check(!frustum_may_see(frustum, box.low, box.high), "the torso behind the eye is kept");
    /* A quarter turn swings the limb to +x, as the vertex stage turns it, and a half turn back. */
    box = actors_cull_box(spheres, 2, row, &(MorkPlacement){ .yaw = QUARTER_TURN });
    check(box.high[0] > 3.0f && box.low[0] > -0.5f && box.high[2] < 0.5f, "a quarter turn does not swing to +x");
    behind.yaw = 2 * QUARTER_TURN;
    box = actors_cull_box(spheres, 2, row, &behind);
    check(!frustum_may_see(frustum, box.low, box.high), "a limb turned away from the eye is kept");
}

static void a_collapsed_bone_is_only_its_point(void)
{
    const ActorSphere spheres[2] = { { .radius = 0.3f }, { .radius = 10.0f } };
    float row[2 * BONE_FLOATS] = {};
    moved_bone(row, 0, 1, 0);
    /* The first person's own head: no size, at the body's middle. */
    row[BONE_FLOATS + 7] = 1.0f;
    MorkBounds box = actors_cull_box(spheres, 2, row, &(MorkPlacement){});
    check(box.high[0] < 0.5f && box.high[1] < 1.5f, "a collapsed bone widens the box");
}

/* Where the actor vertex stage draws `vertex`, relative to the eye: its expressions (ACTOR_VS in actors_render.c),
   which tools/harness/tests/checkout/actor_cull.rs holds to these. */
static void drawn_vertex(const float palette_row[], const MorkPlacement *placement, const MorkActorVertex *vertex,
                         float seen[3])
{
    const float *rows = &palette_row[(size_t)vertex->bone * MORK_FLOATS_PER_BONE];
    float body[3];
    for (int axis = 0; axis < 3; axis++) {
        const float *r = &rows[(size_t)axis * 4];
        body[axis] = r[0] * vertex->position[0] + r[1] * vertex->position[1] + r[2] * vertex->position[2] + r[3];
    }
    float c = cosf(placement->yaw), s = sinf(placement->yaw);
    seen[0] = c * body[0] + s * body[2] + placement->offset[0];
    seen[1] = body[1] + placement->offset[1];
    seen[2] = -s * body[0] + c * body[2] + placement->offset[2];
}

/* A bone turned `about_x` then `about_z`, stretched by `scale` along the mesh's axes before that, and moved. */
static void posed_bone(float out[BONE_FLOATS], float about_x, float about_z, const float scale[3], const float move[3])
{
    float cx = cosf(about_x), sx = sinf(about_x), cz = cosf(about_z), sz = sinf(about_z);
    const float turn[3][3] = { { cz, -sz * cx, sz * sx }, { sz, cz * cx, -cz * sx }, { 0, sx, cx } };
    for (int axis = 0; axis < 3; axis++) {
        for (int column = 0; column < 3; column++) {
            out[axis * 4 + column] = turn[axis][column] * scale[column];
        }
        out[axis * 4 + 3] = move[axis];
    }
}

enum { LIMBS = 3, LIMB_LEVELS = 3, LIMB_VERTICES = 8 };

/* Each level's corners of a box of its own around each bone's place, none about the bone's origin, the levels
   reaching furthest on different sides. */
static void limb_meshes(MorkActorVertex meshes[LIMB_LEVELS][LIMBS * LIMB_VERTICES])
{
    const float places[LIMBS][3] = { { 0.7f, 1.2f, -0.4f }, { -0.9f, 0.3f, 0.6f }, { 0.2f, 2.1f, 0.9f } };
    for (uint32_t level = 0; level < LIMB_LEVELS; level++) {
        for (uint32_t bone = 0; bone < LIMBS; bone++) {
            for (uint32_t corner = 0; corner < LIMB_VERTICES; corner++) {
                MorkActorVertex *vertex = &meshes[level][bone * LIMB_VERTICES + corner];
                *vertex = (MorkActorVertex){ .bone = (uint8_t)bone };
                for (uint32_t axis = 0; axis < 3; axis++) {
                    float reach = axis == level ? 0.9f : 0.35f;
                    vertex->position[axis] = places[bone][axis] + ((corner >> axis & 1) != 0 ? reach : -reach * 0.5f);
                }
            }
        }
    }
}

static void every_vertex_drawn_lies_in_its_box(void)
{
    MorkActorVertex meshes[LIMB_LEVELS][LIMBS * LIMB_VERTICES];
    limb_meshes(meshes);
    const MorkActorVertex *const levels[] = { meshes[0], meshes[1], meshes[2] };
    const uint32_t counts[] = { LIMBS * LIMB_VERTICES, LIMBS * LIMB_VERTICES, LIMBS * LIMB_VERTICES };
    ActorSphere spheres[LIMBS];
    actors_cull_bone_spheres(levels, counts, LIMB_LEVELS, LIMBS, spheres);
    const float scales[LIMBS][3] = { { 3.0f, 0.4f, 1.0f }, { 0.5f, 2.5f, 0.2f }, { 1.0f, 0.3f, 4.0f } };
    const float moves[LIMBS][3] = { { 0.5f, -0.2f, 0.3f }, { -1.0f, 0.8f, 0.0f }, { 0.0f, 0.4f, -1.5f } };
    for (int pose = 0; pose < 8; pose++) {
        float row[LIMBS * BONE_FLOATS];
        for (int bone = 0; bone < LIMBS; bone++) {
            posed_bone(&row[(size_t)bone * BONE_FLOATS], 0.7f * (float)pose + (float)bone,
                       1.3f * (float)pose - 0.6f * (float)bone, scales[bone], moves[bone]);
        }
        MorkPlacement placement = { .offset = { -3.0f, 1.5f, 7.0f }, .yaw = 0.9f * (float)pose };
        MorkBounds box = actors_cull_box(spheres, LIMBS, row, &placement);
        for (uint32_t level = 0; level < LIMB_LEVELS; level++) {
            for (uint32_t v = 0; v < counts[level]; v++) {
                float seen[3];
                drawn_vertex(row, &placement, &meshes[level][v], seen);
                for (int axis = 0; axis < 3; axis++) {
                    check(seen[axis] >= box.low[axis] && seen[axis] <= box.high[axis],
                          "pose %d, level %u, vertex %u is drawn outside its box on axis %d: %g, not %g to %g", pose,
                          (unsigned)level, (unsigned)v, axis, (double)seen[axis], (double)box.low[axis],
                          (double)box.high[axis]);
                }
            }
        }
    }
}

static void the_rows_kept_carry_their_own_data(const Frustum *frustum)
{
    const float at[4] = { 10, -10, 12, -12 };
    MorkBounds boxes[5];
    MorkPlacement placements[5];
    ActorInstance instances[5];
    for (uint32_t row = 0; row < 5; row++) {
        float z = at[row % 4];
        boxes[row] = (MorkBounds){ { -1, -1, z - 1 }, { 1, 1, z + 1 } };
        placements[row] = (MorkPlacement){ .yaw = (float)row };
        instances[row] = (ActorInstance){ .sky = (float)row, .block = (float)row, .row = row };
    }
    MorkPlacement out_placements[5] = {};
    ActorInstance out_instances[5] = {};
    uint32_t seen = actors_cull_compact(frustum, boxes, placements, instances, 1, 4, out_placements, out_instances, 1);
    check(seen == 2, "of rows 1 to 4, not the two in front are kept: %u", (unsigned)seen);
    check(out_instances[1].row == 2 && out_instances[2].row == 4, "the rows kept are not rows 2 and 4 from 1");
    for (uint32_t i = 1; i <= seen; i++) {
        uint32_t row = out_instances[i].row;
        check(out_placements[i].yaw == (float)row && out_instances[i].sky == (float)row,
              "row %u's data came apart", (unsigned)row);
    }
    check(actors_cull_compact(frustum, boxes, placements, instances, 1, 1, out_placements, out_instances, 0) == 0,
          "a range with none in view keeps a row");
}

/* Rows standing all round the camera: of those not submitted, only the ones whose feet are on the picture count as
   left out, and a right cull leaves none out. */
static void the_rows_left_out_are_those_on_the_picture_not_submitted(const Camera *camera, const Frustum *frustum)
{
    /* Ahead, ahead and low, behind, far to one side, and past the far plane. */
    const float feet[][3] = { { 0, 0, 10 }, { 3, -2, 8 }, { 0, 0, -10 }, { 40, 0, 5 }, { 0, 0, 200 } };
    constexpr uint32_t ROWS = sizeof feet / sizeof *feet;
    float view_projection[16];
    camera_view_projection(camera, ASPECT, view_projection);
    MorkPlacement placements[ROWS];
    MorkBounds boxes[ROWS];
    ActorInstance instances[ROWS];
    for (uint32_t row = 0; row < ROWS; row++) {
        placements[row] = (MorkPlacement){ .offset = { feet[row][0], feet[row][1], feet[row][2] } };
        boxes[row] = (MorkBounds){ { feet[row][0] - 0.5f, feet[row][1], feet[row][2] - 0.5f },
                                   { feet[row][0] + 0.5f, feet[row][1] + 2, feet[row][2] + 0.5f } };
        instances[row] = (ActorInstance){ .row = row };
    }
    uint32_t submitted[ROWS] = {};
    check(actors_cull_left_out(view_projection, placements, submitted, 0, ROWS) == 2,
          "with nothing submitted, the two with their feet on the picture are left out");
    check(actors_cull_left_out(view_projection, placements, submitted, 1, 1) == 1 &&
              actors_cull_left_out(view_projection, placements, submitted, 2, 3) == 0,
          "rows outside the range given are counted");
    MorkPlacement seen_placements[ROWS];
    ActorInstance seen_instances[ROWS];
    uint32_t seen =
        actors_cull_compact(frustum, boxes, placements, instances, 0, ROWS, seen_placements, seen_instances, 0);
    actors_cull_mark_submitted(submitted, seen_instances, (MorkKindRange){ .first_row = 0, .rows = seen });
    check(seen == 2 && actors_cull_left_out(view_projection, placements, submitted, 0, ROWS) == 0,
          "a right cull leaves a row on the picture out, of %u submitted", (unsigned)seen);
    /* The draw's ranges, the second one short: the row it does not draw was still seen. */
    memset(submitted, 0, sizeof submitted);
    actors_cull_mark_submitted(submitted, seen_instances, (MorkKindRange){ .first_row = 0, .rows = 1 });
    actors_cull_mark_submitted(submitted, seen_instances, (MorkKindRange){ .first_row = 1, .rows = 0 });
    check(actors_cull_left_out(view_projection, placements, submitted, 0, ROWS) == 1,
          "a range one short of what was seen leaves none out");
}

/* The bytes a plan counts for a store are the ones it allocates, which its arrays fill, each in the block and past the
   one before, scaled to the loaded rigs' largest bone count rather than a fixed bone cap. */
static void a_store_takes_the_bytes_a_plan_counts_for_it(void)
{
    static_assert(sizeof(ActorInstance) == 3 * sizeof(uint32_t), "ActorInstance holds sky, block, row only");
    static const uint32_t BONE_SETS[][3] = { { 3, 0, 17 }, { 3, 0, 70 } };
    constexpr uint32_t KINDS = 3;
    static const uint32_t SLOTS[] = { 0, 1, 640 };
    check(actors_shade_slot_words(17) == 2 + MORK_LIGHT_SLOTS * 1, "17 bones take 1 word per beam record");
    check(actors_shade_slot_words(70) == 2 + MORK_LIGHT_SLOTS * 3, "70 bones take 3 words per beam record");
    check(actors_store_slot_bytes(70) > actors_store_slot_bytes(17), "slot bytes scale with loaded max_bones");
    for (size_t b = 0; b < sizeof BONE_SETS / sizeof *BONE_SETS; b++) {
        const uint32_t *bones = BONE_SETS[b];
        uint32_t max_bones = actors_max_bones(KINDS, bones);
        for (size_t s = 0; s < sizeof SLOTS / sizeof *SLOTS; s++) {
            uint32_t slots = SLOTS[s];
            ActorsStore store = {};
            if (!check(actors_store_make(&store, slots, KINDS, bones), "a store for %u slots is made",
                       (unsigned)slots)) {
                continue;
            }
            size_t planned = actors_store_kinds_bytes(KINDS, bones) + slots * actors_store_slot_bytes(max_bones);
            check(store.bytes == planned, "a store of %u slots allocates %zu bytes, and a plan counts %zu",
                  (unsigned)slots, store.bytes, planned);
            uint32_t expected_shade_cap = slots * actors_shade_slot_words(max_bones);
            check(store.shade_capacity == expected_shade_cap,
                  "shade_capacity is %u, expected %u for %u slots and %u max_bones", (unsigned)store.shade_capacity,
                  (unsigned)expected_shade_cap, (unsigned)slots, (unsigned)max_bones);
            const struct {
                const void *array;
                size_t bytes;
            } arrays[] = {
                { store.spheres[0], bones[0] * sizeof(ActorSphere) },
                { store.spheres[1], bones[1] * sizeof(ActorSphere) },
                { store.spheres[2], bones[2] * sizeof(ActorSphere) },
                { store.boxes, slots * sizeof(MorkBounds) },
                { store.row_placements, slots * sizeof(MorkPlacement) },
                { store.row_instances, slots * sizeof(ActorInstance) },
                { store.row_submitted, slots * sizeof(uint32_t) },
                { store.seen_placements, slots * sizeof(MorkPlacement) },
                { store.seen_instances, slots * sizeof(ActorInstance) },
                { store.shade_words, (size_t)store.shade_capacity * sizeof(uint32_t) },
            };
            const unsigned char *next = store.block;
            for (size_t i = 0; i < sizeof arrays / sizeof *arrays; i++) {
                check(arrays[i].array == next, "array %zu of %u slots does not follow the one before", i,
                      (unsigned)slots);
                next += arrays[i].bytes;
            }
            check(next == (const unsigned char *)store.block + store.bytes,
                  "the arrays of %u slots do not fill the block", (unsigned)slots);
            actors_store_free(&store);
            check(store.block == nullptr && store.bytes == 0, "a freed store holds nothing");
        }
    }
}

void actors_cull_checks(void)
{
    const Camera camera = { .forward = { 0, 0, 1 }, .fov_y = 1.2f, .near = 0.1f, .far = 100.0f };
    Frustum frustum;
    camera_frustum(&camera, ASPECT, &frustum);
    spheres_hold_every_level_s_vertices();
    a_body_in_front_is_seen_and_one_behind_is_not(&frustum);
    a_body_across_each_plane_is_seen(&frustum);
    a_limb_reaches_into_view(&frustum);
    a_collapsed_bone_is_only_its_point();
    every_vertex_drawn_lies_in_its_box();
    the_rows_kept_carry_their_own_data(&frustum);
    the_rows_left_out_are_those_on_the_picture_not_submitted(&camera, &frustum);
    a_store_takes_the_bytes_a_plan_counts_for_it();
}
