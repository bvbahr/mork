/* Faceted-ground plants scene, procedural mesh skirt, LOD hysteresis, and what struck and aimed-at plants
   are drawn from
   (unit_test.h), over a mocked `mork_core_column_plants` and the embedded `plants.bin`. */

#include <math.h>
#include <string.h>

#include "made_up_gpu.h"
#include "plants_render.h"
#include "plants_scene.h"
#include "test_check.h"
#include "unit_test.h"

/* One more than hold the most struck plants. */
constexpr uint32_t MOCK_COLUMNS_CAP = PLANTS_MAX_STRUCK / MORK_COLUMN_PLANTS + 1;

typedef struct MockColumn {
    int32_t cx;
    int32_t cz;
    uint32_t cold_replies;
    uint32_t count;
    MorkPlantInstance plants[MORK_COLUMN_PLANTS];
} MockColumn;

static struct {
    MockColumn cols[MOCK_COLUMNS_CAP];
    uint32_t len;
    uint32_t calls;
    uint32_t calls_for_target;
    int32_t target_cx;
    int32_t target_cz;
    MorkResult force_error;
    MorkColumnPos dirty[64];
    uint32_t dirty_len;
    uint8_t dirty_overflow;
} mock;

static void mock_reset(void)
{
    memset(&mock, 0, sizeof mock);
    mock.force_error = MorkResult_Ok;
}

static MockColumn *mock_add_column(int32_t cx, int32_t cz, uint32_t cold_replies)
{
    if (!check(mock.len < MOCK_COLUMNS_CAP, "mock plant columns capacity")) {
        return nullptr;
    }
    MockColumn *col = &mock.cols[mock.len++];
    *col = (MockColumn){ .cx = cx, .cz = cz, .cold_replies = cold_replies };
    return col;
}

MorkResult mork_core_column_plants(MorkCore *core, int32_t cx, int32_t cz, MorkPlantInstance *out, uint32_t *out_count,
                                   uint8_t *out_ready)
{
    (void)core;
    mock.calls++;
    if (cx == mock.target_cx && cz == mock.target_cz) {
        mock.calls_for_target++;
    }
    if (mock.force_error != MorkResult_Ok) {
        return mock.force_error;
    }
    for (uint32_t i = 0; i < mock.len; i++) {
        MockColumn *col = &mock.cols[i];
        if (col->cx == cx && col->cz == cz) {
            if (col->cold_replies > 0u) {
                col->cold_replies--;
                *out_count = 0u;
                *out_ready = 0u;
                return MorkResult_Ok;
            }
            if (col->count > 0u) {
                memcpy(out, col->plants, (size_t)col->count * sizeof *out);
            }
            *out_count = col->count;
            *out_ready = 1u;
            return MorkResult_Ok;
        }
    }
    *out_count = 0u;
    *out_ready = 1u;
    return MorkResult_Ok;
}

MorkResult mork_core_drain_dirty_plant_columns(MorkCore *core, MorkColumnPos *out, uint32_t cap, uint32_t *out_count,
                                               uint8_t *out_overflow)
{
    (void)core;
    if (mock.force_error != MorkResult_Ok) {
        return mock.force_error;
    }
    uint32_t n = mock.dirty_len < cap ? mock.dirty_len : cap;
    if (n > 0u) {
        memcpy(out, mock.dirty, (size_t)n * sizeof *out);
    }
    *out_count = n;
    *out_overflow = (mock.dirty_overflow != 0u || mock.dirty_len > cap) ? 1u : 0u;
    mock.dirty_len = 0u;
    mock.dirty_overflow = 0u;
    return MorkResult_Ok;
}

static Camera make_camera(int32_t cx, int32_t cy, int32_t cz, float ox, float oy, float oz, float fx, float fy,
                          float fz, float far_m)
{
    return (Camera){
        .eye = { .chunk = { cx, cy, cz }, .offset = { ox, oy, oz } },
        .forward = { fx, fy, fz },
        .fov_y = 1.04719755f,
        .near = 0.1f,
        .far = far_m,
    };
}

static MorkPlantInstance make_plant_m(float wx, float wy, float wz, uint8_t shape, uint16_t look, uint8_t damage_stage,
                                      uint8_t highlighted)
{
    /* 1 m = 2 voxels = 2 * 256 = 512 Q-units. */
    return (MorkPlantInstance){
        .at_q = { (int64_t)llroundf(wx * 512.0f), (int64_t)llroundf(wz * 512.0f) },
        .height_q = (int64_t)llroundf(wy * 512.0f),
        .look = look,
        .shape = shape,
        .cell = 0,
        .tree = shape < 5u || (shape >= 9u && shape < 12u) ? 1u : 0u,
        .damage_stage = damage_stage,
        .highlighted = highlighted,
    };
}

/* The vertex index `i` of the bundle names, read out as nothing aligns it. */
static PlantVertex vertex_at(const PlantMeshTable *table, uint32_t i)
{
    uint32_t index = 0;
    memcpy(&index, table->indices + (size_t)i * sizeof index, sizeof index);
    PlantVertex vertex;
    memcpy(&vertex, table->vertices + (size_t)index * sizeof vertex, sizeof vertex);
    return vertex;
}

/* Must fail without rule: every procedural plant mesh (all 16 shapes × 2 forms) must extend its
   base skirt below `-(base_reach + 0.25 m)` at full base width so a 45° slope never leaves a
   floating corner, and must unpack cleanly with valid normals and vertex colours. */
static void check_embedded_meshes_and_slope_skirts(const PlantMeshTable *table)
{
    check(table->vertex_count > 0u, "embedded plant meshes have vertices");
    for (uint32_t b = 0; b < PLANTS_BUCKETS; b++) {
        const PlantMeshEntry *e = &table->entries[b];
        uint32_t shape = b / PLANTS_FORMS;
        uint32_t form = b % PLANTS_FORMS;
        check(e->mesh.count > 0u && e->mesh.count % 3u == 0u, "shape %u form %u has whole triangles", shape, form);
        float required_depth = -(e->base_reach + 0.25f);
        check(e->min_y <= required_depth,
              "shape %u form %u skirt min_y %.3f reaches below 45-deg slope depth %.3f (base_reach %.3f)",
              shape, form, (double)e->min_y, (double)required_depth, (double)e->base_reach);
        uint32_t skirt_verts = 0;
        float max_skirt_reach = 0.0f;
        for (uint32_t i = e->mesh.first; i < e->mesh.first + e->mesh.count; i++) {
            PlantVertex v = vertex_at(table, i);
            float n[3] = { (float)v.normal[0] / 127.0f, (float)v.normal[1] / 127.0f, (float)v.normal[2] / 127.0f };
            check(fabsf(sqrtf(n[0] * n[0] + n[1] * n[1] + n[2] * n[2]) - 1.0f) < 2e-2f,
                  "shape %u form %u index %u has unit normal", shape, form, i);
            check(v.color[3] == UINT16_MAX, "shape %u form %u index %u stands, not lies on the ground", shape, form, i);
            if (v.pos[1] <= required_depth + 1e-3f) {
                skirt_verts++;
                float r = hypotf(v.pos[0], v.pos[2]);
                if (r > max_skirt_reach) {
                    max_skirt_reach = r;
                }
            }
        }
        check(skirt_verts >= 3u, "shape %u form %u has skirt bottom ring vertices", shape, form);
        check(max_skirt_reach >= e->base_reach * 0.90f,
              "shape %u form %u skirt bottom reach %.3f covers base_reach %.3f",
              shape, form, (double)max_skirt_reach, (double)e->base_reach);
    }
}

static void opened(PlantScene *scene)
{
    check(plants_scene_open(scene), "the scene opens");
}

/* Non-faceted sessions allocate nothing, call no core plant API, and submit zero instances. */
static void check_non_faceted_does_nothing(const PlantMeshTable *table)
{
    mock_reset();
    PlantScene scene = {};
    Camera cam = make_camera(0, 0, 0, 4.0f, 2.0f, 4.0f, 0.0f, 0.0f, 1.0f, 128.0f);
    MorkCore *fake_core = (MorkCore *)&mock;
    check(plants_scene_prepare(&scene, fake_core, table, &cam, 16.0f / 9.0f, false, true),
          "non-faceted prepare succeeds");
    check(mock.calls == 0u, "non-faceted prepare makes zero core calls");
    check(scene.store == nullptr, "non-faceted prepare allocates no store");
    check(scene.frame_instances == 0u && scene.frame_draws == 0u && scene.frames == 0u,
          "non-faceted prepare submits nothing");
    plants_scene_shutdown(&scene);
}

/* Cold columns (`ready == 0`) are never cached and are retried on the next frame; warm columns are
   cached and not re-fetched until `plants_scene_reset`. */
static void check_cold_column_retry_and_cache(const PlantMeshTable *table)
{
    mock_reset();
    mock.target_cx = 0;
    mock.target_cz = 1;
    MockColumn *col = mock_add_column(0, 1, 1);
    if (col == nullptr) {
        return;
    }
    col->count = 2;
    col->plants[0] = make_plant_m(3.0f, 0.0f, 11.0f, 0, 0, 0, 0);
    col->plants[1] = make_plant_m(5.0f, 0.0f, 13.0f, 5, 128, 0, 0);

    PlantScene scene = {};
    opened(&scene);
    Camera cam = make_camera(0, 0, 0, 4.0f, 2.0f, 2.0f, 0.0f, 0.0f, 1.0f, 64.0f);
    MorkCore *fake_core = (MorkCore *)&mock;

    PlantScene unopened = {};
    check(!plants_scene_prepare(&unopened, fake_core, table, &cam, 16.0f / 9.0f, true, true) && unopened.store == nullptr
              && mock.calls == 0u,
          "a frame allocates nothing for a scene that was not opened");

    check(plants_scene_prepare(&scene, fake_core, table, &cam, 16.0f / 9.0f, true, true), "cold frame prepares");
    check(scene.frame_cold_columns == 1u, "cold column counted on first frame");
    check(scene.frame_instances == 0u, "cold column submits zero instances");
    check(mock.calls_for_target == 1u, "cold column queried once");

    check(plants_scene_prepare(&scene, fake_core, table, &cam, 16.0f / 9.0f, true, true), "warm frame prepares");
    check(scene.frame_cold_columns == 0u, "ready column no longer cold");
    check(scene.frame_instances == 2u && scene.frame_draws == 2u, "both warm plants submitted in 2 buckets");
    check(mock.calls_for_target == 2u, "cold column retried once ready");

    check(plants_scene_prepare(&scene, fake_core, table, &cam, 16.0f / 9.0f, true, true), "cached frame prepares");
    check(scene.frame_instances == 2u, "cached plants still submitted");
    check(mock.calls_for_target == 2u, "cached column not re-queried from core");

    plants_scene_reset(&scene);
    check(plants_scene_prepare(&scene, fake_core, table, &cam, 16.0f / 9.0f, true, true), "reset frame prepares");
    check(mock.calls_for_target == 3u, "reset invalidates cache and re-queries core");

    plants_scene_shutdown(&scene);
}

/* Distance hysteresis at 26 m / 22 m prevents popping when walking across the boundary, and turning
   away frustum-culls every plant cleanly. */
static void check_hysteresis_and_frustum_cull(const PlantMeshTable *table)
{
    mock_reset();
    /* Plant at (4, 0, 24) inside chunk column (0, 3). */
    MockColumn *col = mock_add_column(0, 3, 0);
    if (col == nullptr) {
        return;
    }
    col->count = 1;
    col->plants[0] = make_plant_m(4.0f, 0.0f, 24.0f, 2, 0, 0, 0);

    PlantScene scene = {};
    opened(&scene);
    MorkCore *fake_core = (MorkCore *)&mock;
    const uint32_t full_bucket = 2u * PLANTS_FORMS;
    const uint32_t far_bucket = 2u * PLANTS_FORMS + 1u;

    /* At z = 0 (dist = 24 m, inside [22, 26]): enters in full form. */
    Camera c0 = make_camera(0, 0, 0, 4.0f, 0.0f, 0.0f, 0.0f, 0.0f, 1.0f, 128.0f);
    check(plants_scene_prepare(&scene, fake_core, table, &c0, 16.0f / 9.0f, true, true), "dist 24 m");
    check(scene.ranges[full_bucket].count == 1u && scene.ranges[far_bucket].count == 0u,
          "starts in full form at 24 m");

    /* Step back to z = -3 (dist = 27 m > 26 m): flips to far form. */
    Camera c1 = make_camera(0, 0, -1, 4.0f, 0.0f, 5.0f, 0.0f, 0.0f, 1.0f, 128.0f);
    check(plants_scene_prepare(&scene, fake_core, table, &c1, 16.0f / 9.0f, true, true), "dist 27 m");
    check(scene.ranges[full_bucket].count == 0u && scene.ranges[far_bucket].count == 1u,
          "switches to far form past 26 m");

    /* Step forward to z = 1 (dist = 23 m, inside [22, 26]): stays in far form (hysteresis). */
    Camera c2 = make_camera(0, 0, 0, 4.0f, 0.0f, 1.0f, 0.0f, 0.0f, 1.0f, 128.0f);
    check(plants_scene_prepare(&scene, fake_core, table, &c2, 16.0f / 9.0f, true, true), "dist 23 m returning");
    check(scene.ranges[full_bucket].count == 0u && scene.ranges[far_bucket].count == 1u,
          "holds far form at 23 m without flicker");

    /* Step forward to z = 2.5 (dist = 21.5 m < 22 m): flips back to full form. */
    Camera c3 = make_camera(0, 0, 0, 4.0f, 0.0f, 2.5f, 0.0f, 0.0f, 1.0f, 128.0f);
    check(plants_scene_prepare(&scene, fake_core, table, &c3, 16.0f / 9.0f, true, true), "dist 21.5 m");
    check(scene.ranges[full_bucket].count == 1u && scene.ranges[far_bucket].count == 0u,
          "switches back to full form within 22 m");

    /* Step back to z = 0.5 (dist = 23.5 m, inside [22, 26]): stays in full form (hysteresis). */
    Camera c4 = make_camera(0, 0, 0, 4.0f, 0.0f, 0.5f, 0.0f, 0.0f, 1.0f, 128.0f);
    check(plants_scene_prepare(&scene, fake_core, table, &c4, 16.0f / 9.0f, true, true), "dist 23.5 m retreating");
    check(scene.ranges[full_bucket].count == 1u && scene.ranges[far_bucket].count == 0u,
          "holds full form at 23.5 m without flicker");

    /* Turn 180 degrees away: plant is behind camera and must be frustum-culled. */
    Camera c_back = make_camera(0, 0, 0, 4.0f, 0.0f, 2.5f, 0.0f, 0.0f, -1.0f, 128.0f);
    check(plants_scene_prepare(&scene, fake_core, table, &c_back, 16.0f / 9.0f, true, true), "facing away");
    check(scene.frame_instances == 0u && scene.frame_draws == 0u && scene.frame_triangles == 0u,
          "plant behind camera is frustum-culled");

    plants_scene_shutdown(&scene);
}

/* Whether two ranges are the same indices. */
static bool same_range(PlantMeshRange a, PlantMeshRange b)
{
    return a.first == b.first && a.count == b.count;
}

/* Whether two ranges are of the same triangles, wherever in the bundle they stand and however they are coloured. */
static bool same_geometry(const PlantMeshTable *table, PlantMeshRange a, PlantMeshRange b)
{
    if (a.count != b.count) {
        return false;
    }
    for (uint32_t i = 0; i < a.count; i++) {
        PlantVertex of_a = vertex_at(table, a.first + i);
        PlantVertex of_b = vertex_at(table, b.first + i);
        for (int axis = 0; axis < 3; axis++) {
            if (fabsf(of_a.pos[axis] - of_b.pos[axis]) > 1e-4f) {
                return false;
            }
        }
    }
    return true;
}

/* The middle, seen from above, of the corners of `range` but for those that lie on the ground about a tree. */
static void middle_of(const PlantMeshTable *table, PlantMeshRange range, bool tree, float middle[2])
{
    float sum[2] = {};
    float count = 0.0f;
    for (uint32_t i = range.first; i < range.first + range.count; i++) {
        PlantVertex v = vertex_at(table, i);
        if (!tree || v.color[3] != 0u) {
            sum[0] += v.pos[0];
            sum[1] += v.pos[2];
            count += 1.0f;
        }
    }
    middle[0] = sum[0] / count;
    middle[1] = sum[1] / count;
}

/* Must fail without rule: what a blow leaves is another shape for each side it is told on, and stands toward that
   side (struck_side in cracks.rs: side 0 along x, side 2 along z), measured from the middle of all sides, as a
   crooked trunk stands beside its foot. One stage's cuts are ragged, so each leans within a sixth of a turn of its
   side, and those of a shape's stages and sides together within half a side of theirs. */
static void check_struck_sides(const PlantMeshTable *table)
{
    constexpr float turn = 6.28318530718f;
    for (uint32_t shape = 0; shape < MORK_PLANT_SHAPES; shape++) {
        bool tree = table->rests[shape].count > 0u;
        float along = 0.0f;
        float beside = 0.0f;
        for (uint32_t stage = 0; stage < MORK_CRACK_STAGES; stage++) {
            const PlantMeshRange *wounds = table->wounds[shape][stage];
            float middles[MORK_PLANT_SIDES][2];
            float centre[2] = {};
            for (uint32_t side = 0; side < MORK_PLANT_SIDES; side++) {
                for (uint32_t other = side + 1u; other < MORK_PLANT_SIDES; other++) {
                    check(!same_geometry(table, wounds[side], wounds[other]),
                          "shape %u stage %u is of another shape on side %u than on %u", shape, stage + 1u, side, other);
                }
                middle_of(table, wounds[side], tree, middles[side]);
                centre[0] += middles[side][0] / (float)MORK_PLANT_SIDES;
                centre[1] += middles[side][1] / (float)MORK_PLANT_SIDES;
            }
            for (uint32_t side = 0; side < MORK_PLANT_SIDES; side++) {
                float angle = (float)side * (turn / (float)MORK_PLANT_SIDES);
                float out[2] = { middles[side][0] - centre[0], middles[side][1] - centre[1] };
                float ahead = out[0] * cosf(angle) + out[1] * sinf(angle);
                float aside = out[1] * cosf(angle) - out[0] * sinf(angle);
                check(ahead > 0.01f && fabsf(atan2f(aside, ahead)) < turn / 6.0f,
                      "shape %u stage %u side %u stands %.3f m toward its side and %.3f m beside it", shape, stage + 1u,
                      side, (double)ahead, (double)aside);
                along += ahead;
                beside += aside;
            }
        }
        check(fabsf(atan2f(beside, along)) < turn / (2.0f * (float)MORK_PLANT_SIDES),
              "shape %u: its sides are turned by %.2f of a turn", shape, (double)(atan2f(beside, along) / turn));
    }
}

/* Every stage of every shape shows more than the one before on every side, and what a tree is drawn from when struck
   stays within its own whole shape but for what lies on the ground before it. */
static void check_struck_meshes(const PlantMeshTable *table)
{
    for (uint32_t shape = 0; shape < MORK_PLANT_SHAPES; shape++) {
        const PlantMeshEntry *full = &table->entries[(size_t)shape * PLANTS_FORMS];
        bool tree = table->rests[shape].count > 0u;
        for (uint32_t side = 0; side < MORK_PLANT_SIDES; side++) {
            for (uint32_t stage = 0; stage < MORK_CRACK_STAGES; stage++) {
                PlantMeshRange wound = table->wounds[shape][stage][side];
                check(stage == 0u || wound.count > table->wounds[shape][stage - 1u][side].count,
                      "shape %u side %u shows more at stage %u than before", shape, side, stage + 1u);
                float reach = 0.0f;
                for (uint32_t i = wound.first; i < wound.first + wound.count; i++) {
                    PlantVertex v = vertex_at(table, i);
                    if (!tree || v.color[3] != 0u) {
                        reach = fmaxf(reach, hypotf(v.pos[0], v.pos[2]));
                    }
                }
                check(reach <= full->radius + 0.01f, "shape %u stage %u side %u reaches %.2f m, whole %.2f m", shape,
                      stage + 1u, side, (double)reach, (double)full->radius);
            }
        }
    }
}

/* Must fail without rule: a struck tree is drawn from the parts of its stage and side in the place of its whole
   shape, in full form however far; a struck rock stays whole, its cracks over it; the plant aimed at is told with
   the parts it is drawn from; and past the most struck ones the rest are drawn whole. */
static void check_struck_and_aimed(const PlantMeshTable *table)
{
    mock_reset();
    MockColumn *trees = mock_add_column(0, 1, 0);
    MockColumn *rocks = mock_add_column(0, 5, 0);
    if (trees == nullptr || rocks == nullptr) {
        return;
    }
    trees->count = 2;
    trees->plants[0] = make_plant_m(2.0f, 0.0f, 10.0f, 0, 0, 0, 0);
    trees->plants[1] = make_plant_m(5.0f, 0.0f, 10.0f, 0, 0, 2, 1);
    trees->plants[1].cell = 1;
    trees->plants[1].damage_side = 3;
    trees->plants[1].rise[0] = (int32_t)MORK_PLANT_RISE / 2;
    rocks->count = 2;
    rocks->plants[0] = make_plant_m(2.0f, 0.0f, 42.0f, 8, 0, 3, 0);
    rocks->plants[0].damage_side = 5;
    rocks->plants[1] = make_plant_m(5.0f, 0.0f, 42.0f, 8, 0, 0, 0);
    rocks->plants[1].cell = 1;

    PlantScene scene = {};
    opened(&scene);
    Camera cam = make_camera(0, 0, 0, 3.5f, 1.5f, 2.0f, 0.0f, 0.0f, 1.0f, 64.0f);
    MorkCore *fake_core = (MorkCore *)&mock;
    constexpr uint32_t rock_bucket = 8 * PLANTS_FORMS;

    check(plants_scene_prepare(&scene, fake_core, table, &cam, 16.0f / 9.0f, true, true), "struck frame");
    check(scene.ranges[0].count == 1u, "the whole tree alone is in its bucket");
    check(scene.ranges[rock_bucket].count == 1u && scene.ranges[rock_bucket + 1u].count == 1u,
          "the struck rock keeps its full form 40 m away, the whole one beside it is in far form");
    check(scene.struck_count == 2u && scene.struck_first == 3u && scene.frame_instances == 4u,
          "two struck ones follow the three of the buckets, four plants in all");
    check(scene.frame_draws == 6u, "three buckets, two parts of a tree, a rock's cracks: %u draws", scene.frame_draws);
    const PlantStruck *tree = &scene.struck[0];
    const PlantStruck *rock = &scene.struck[1];
    check(tree->tree && same_range(tree->rest, table->rests[0]) && same_range(tree->wound, table->wounds[0][1][3]),
          "the tree is broken as its stage and side have it");
    check(!rock->tree && same_range(rock->wound, table->wounds[8][2][5]), "the rock has its stage and side's cracks");
    const PlantInstanceGpu *at = &scene.store->sorted[scene.struck_first];
    check(at[0].place[0] == 1.5f && at[1].place[0] == -1.5f, "each struck one's instance is its own");
    check(at[0].style[1] == 0.5f && at[0].style[2] == 0.0f && at[0].style[3] == 2.0f && at[1].style[3] == 3.0f,
          "its instance has the ground's rise and its stage");
    check(scene.aimed.at.place[0] == 1.5f && same_range(scene.aimed.parts[0], tree->rest)
              && same_range(scene.aimed.parts[1], tree->wound),
          "the line about the tree aimed at follows what is left of it");

    /* A run's own aim. */
    trees->plants[1].highlighted = 0;
    scene.has_shown_aim = true;
    scene.shown_aim = (PlantPlace){ .cx = 0, .cz = 5, .cell = 0 };
    plants_scene_reset(&scene);
    check(plants_scene_prepare(&scene, fake_core, table, &cam, 16.0f / 9.0f, true, true), "shown aim frame");
    check(same_range(scene.aimed.parts[0], table->entries[rock_bucket].mesh) && scene.aimed.parts[1].count == 0u,
          "the line about a rock, struck or not, is about all of it");
    scene.has_shown_aim = false;
    check(plants_scene_prepare(&scene, fake_core, table, &cam, 16.0f / 9.0f, true, true), "no aim frame");
    check(scene.aimed.parts[0].count == 0u, "aiming at nothing, no plant is told");
    plants_scene_shutdown(&scene);

    /* A row of columns straight ahead, all their trees struck: a column more than are drawn so. */
    mock_reset();
    for (int32_t cz = 1; cz <= (int32_t)MOCK_COLUMNS_CAP; cz++) {
        MockColumn *col = mock_add_column(0, cz, 0);
        if (col == nullptr) {
            return;
        }
        col->count = MORK_COLUMN_PLANTS;
        for (uint32_t i = 0; i < MORK_COLUMN_PLANTS; i++) {
            col->plants[i] = make_plant_m(3.0f + (float)i, 0.0f, (float)cz * 8.0f + 4.0f, 0, 0, 1, 0);
            col->plants[i].cell = (uint8_t)i;
        }
    }
    Camera row = make_camera(0, 0, 0, 4.5f, 1.5f, 0.0f, 0.0f, 0.0f, 1.0f, 200.0f);
    scene = (PlantScene){};
    opened(&scene);
    check(plants_scene_prepare(&scene, fake_core, table, &row, 16.0f / 9.0f, true, true), "crowded frame");
    check(scene.struck_count == PLANTS_MAX_STRUCK && scene.struck_first == MORK_COLUMN_PLANTS,
          "the most struck ones are drawn so, and the rest whole");
    plants_scene_shutdown(&scene);
}

/* How many of the draws kept were of `range` and `instances` of it. */
static int draws_of(PlantMeshRange range, int instances)
{
    int found = 0;
    for (int i = 0; i < made_up_draws.count; i++) {
        found += made_up_draws.drawn[i].first == (int)range.first && made_up_draws.drawn[i].elements == (int)range.count
              && made_up_draws.drawn[i].instances == instances;
    }
    return found;
}

/* A frame of `renderer`'s from `camera`, and what it says it marked. */
static PlantsMarked drawn_frame(PlantsRenderer *renderer, const Camera *camera)
{
    SkyUniforms sky = {};
    CarriedLights carried = {};
    CarriedUniforms seen = {};
    BeamLights beams = {};
    BeamUniforms beamed = {};
    made_up_draws = (MadeUpDraws){ .kept = true };
    return plants_render_draw(renderer, camera, 16.0f / 9.0f, 720.0f, &sky, &carried, &seen, &beams, &beamed, nullptr);
}

/* Must fail without rule: a frame says of the struck plants and of the one aimed at what it drew, not what was
   prepared for it, and a faceted renderer has the scene's store before its first frame. */
static void check_marks_are_counted_as_drawn(const PlantMeshTable *table)
{
    mock_reset();
    MockColumn *trees = mock_add_column(0, 1, 0);
    MockColumn *rocks = mock_add_column(0, 2, 0);
    if (trees == nullptr || rocks == nullptr) {
        return;
    }
    trees->count = 1;
    trees->plants[0] = make_plant_m(3.0f, 0.0f, 10.0f, 0, 0, 2, 1);
    trees->plants[0].damage_side = 3;
    rocks->count = 1;
    rocks->plants[0] = make_plant_m(5.0f, 0.0f, 18.0f, 8, 0, 3, 0);
    MorkCore *fake_core = (MorkCore *)&mock;
    Camera cam = make_camera(0, 0, 0, 3.5f, 1.5f, 2.0f, 0.0f, 0.0f, 1.0f, 64.0f);
    Camera away = make_camera(0, 0, 0, 3.5f, 1.5f, 2.0f, 0.0f, 0.0f, -1.0f, 64.0f);
    MorkViewSettings view = {};
    MorkUiLook look = { .crosshair = { .shown = 1, .plant_mark = { .shown = 1, .line_px = 2.0f } } };
    PlantMeshRange wound = table->wounds[0][1][3];
    PlantMeshRange cracks = table->wounds[8][2][0];
    constexpr int line_sides = 8;

    PlantsRenderer renderer;
    check(plants_render_init(&renderer, &view, &look, (LightCheckShading){}, false) && renderer.scene.store == nullptr,
          "a renderer of no faceted world has no store");
    /* A join of a faceted world opens it, and one the GPU fails can be made again, looking the same. */
    check(!plants_render_upload(&renderer, fake_core, &cam, 16.0f / 9.0f, true, true) && renderer.scene.store == nullptr
              && mock.calls == 0u,
          "a frame makes nothing for a renderer that was not opened");
    constexpr uint32_t makes = 9;
    for (uint32_t refused = 1; refused <= makes; refused++) {
        made_up_draws.refuses = refused;
        check(!plants_render_open(&renderer) && made_up_draws.refuses == 0 && renderer.scene.store == nullptr
                  && renderer.vertices.id == 0 && renderer.solid.pipeline.id == 0 && renderer.mark.shown != 0u,
              "with make %u refused it does not open, holds nothing and keeps its look", refused);
    }
    check(plants_render_open(&renderer) && renderer.scene.store != nullptr, "it opens once the GPU has it");
    uint32_t vertices = renderer.vertices.id;
    check(plants_render_open(&renderer) && renderer.vertices.id == vertices, "opened again, it is as it was");
    check(plants_render_upload(&renderer, fake_core, &cam, 16.0f / 9.0f, true, true), "and its first frame is prepared");
    check(drawn_frame(&renderer, &cam).struck == 2u, "and drawn");
    plants_render_shutdown(&renderer);
    check(plants_render_init(&renderer, &view, &look, (LightCheckShading){}, true) && renderer.scene.store != nullptr,
          "a faceted renderer has the store its first frame needs");
    check(plants_render_upload(&renderer, fake_core, &cam, 16.0f / 9.0f, true, true), "the frame is prepared");

    PlantsMarkedSpread spread = {};
    PlantsMarked marked = drawn_frame(&renderer, &cam);
    plants_marked_count(&spread, marked);
    check(marked.struck == 2u && marked.aimed, "%u struck plants drawn, and the line", marked.struck);
    check(draws_of(wound, 1) == 1 && draws_of(cracks, 1) == 1 && draws_of(wound, line_sides) == 1,
          "the tree's broken part, the rock's cracks and the line about the tree are drawn once each");

    renderer.mark.shown = 0;
    marked = drawn_frame(&renderer, &cam);
    plants_marked_count(&spread, marked);
    check(marked.struck == 2u && !marked.aimed && draws_of(wound, line_sides) == 0,
          "with the mark off the plant aimed at is told and no line is drawn");
    renderer.mark.shown = 1;

    renderer.scene.struck[0].wound.count = 0;
    marked = drawn_frame(&renderer, &cam);
    plants_marked_count(&spread, marked);
    check(marked.struck == 1u && marked.aimed, "a wound with nothing to draw is not drawn: %u", marked.struck);

    check(plants_render_upload(&renderer, fake_core, &away, 16.0f / 9.0f, true, true), "a look away is prepared");
    marked = drawn_frame(&renderer, &away);
    check(marked.struck == 0u && !marked.aimed && made_up_draws.count == 0, "with none in view none is drawn");
    check(spread.frames == 3u && spread.fewest_struck == 1u && spread.most_struck == 2u && spread.aimed_frames == 2u,
          "the spread is of what the frames drew");
    plants_marked_count(&spread, marked);
    check(spread.fewest_struck == 0u && spread.most_struck == 2u, "a frame of none counts too");

    plants_render_shutdown(&renderer);
    made_up_draws = (MadeUpDraws){};
}

/* P4 (`looks-woods-part1-fixes.md`): plants draw past 248 m to the full content view distance and
   kept ring (e.g. 256 m + 8 m ring and wider shallow views), and an out-of-range far plane fails
   loudly instead of silently capping. */
static void check_far_view_reach_covers_content_limit(const PlantMeshTable *table)
{
    mock_reset();
    /* Column cz = 32 sits at z in [256, 264) m, past the old 31-column (248 m) cap. */
    MockColumn *col_far = mock_add_column(0, 32, 0);
    MockColumn *col_wider = mock_add_column(0, 63, 0);
    if (col_far == nullptr || col_wider == nullptr) {
        return;
    }
    col_far->count = 1;
    col_far->plants[0] = make_plant_m(4.0f, 0.0f, 260.0f, 0, 0, 0, 0);
    col_wider->count = 1;
    col_wider->plants[0] = make_plant_m(4.0f, 0.0f, 508.0f, 0, 0, 0, 0);

    PlantScene scene = {};
    opened(&scene);
    MorkCore *fake_core = (MorkCore *)&mock;

    Camera c264 = make_camera(0, 0, 0, 4.0f, 1.5f, 0.0f, 0.0f, 0.0f, 1.0f, 264.0f);
    check(plants_scene_prepare(&scene, fake_core, table, &c264, 16.0f / 9.0f, true, true), "264 m view prepares");
    check(scene.frame_instances == 1u, "plant at 260 m draws within 256 m + 8 m ring view");

    Camera c512 = make_camera(0, 0, 0, 4.0f, 1.5f, 0.0f, 0.0f, 0.0f, 1.0f, 512.0f);
    check(plants_scene_prepare(&scene, fake_core, table, &c512, 16.0f / 9.0f, true, true), "512 m view prepares");
    check(scene.frame_instances == 2u, "plants at 260 m and 508 m draw in wider shallow view");

    Camera c_over = make_camera(0, 0, 0, 4.0f, 1.5f, 0.0f, 0.0f, 0.0f, 1.0f, 1200.0f);
    check(!plants_scene_prepare(&scene, fake_core, table, &c_over, 16.0f / 9.0f, true, true),
          "over-limit far plane is refused rather than silently capped");

    plants_scene_shutdown(&scene);
}

/* Dirty plant columns drained from core evict only the named column while preserving neighbour
   slots and their LOD hysteresis; an overflow resets the entire cache. */
static void check_dirty_column_invalidation_and_overflow(const PlantMeshTable *table)
{
    mock_reset();
    MockColumn *c0 = mock_add_column(0, 3, 0);
    MockColumn *c1 = mock_add_column(1, 3, 0);
    if (c0 == nullptr || c1 == nullptr) {
        return;
    }
    c0->count = 1;
    c0->plants[0] = make_plant_m(4.0f, 0.0f, 24.0f, 0, 0, 0, 0);
    c1->count = 1;
    c1->plants[0] = make_plant_m(12.0f, 0.0f, 24.0f, 0, 0, 0, 0);

    PlantScene scene = {};
    opened(&scene);
    MorkCore *fake_core = (MorkCore *)&mock;

    /* Populate both columns at dist > 26 m so both latch into far_mask. */
    Camera far_cam = make_camera(0, 0, -1, 8.0f, 0.0f, 4.0f, 0.0f, 0.0f, 1.0f, 44.0f);
    check(plants_scene_prepare(&scene, fake_core, table, &far_cam, 16.0f / 9.0f, true, true), "seed both far");
    check(scene.frame_instances == 2u && scene.ranges[1].count == 2u, "both columns start in far form");

    /* Step into hysteresis band (dist ~ 24 m) with a strictly narrower frustum so no unseen
       columns enter, remove plant in (0, 3), and mark only (0, 3) dirty. */
    c0->count = 0;
    mock.dirty[0] = (MorkColumnPos){ .cx = 0, .cz = 3 };
    mock.dirty_len = 1u;
    mock.calls = 0u;
    Camera mid_cam = make_camera(0, 0, 0, 8.0f, 0.0f, 0.0f, 0.0f, 0.0f, 1.0f, 30.0f);
    check(plants_scene_prepare(&scene, fake_core, table, &mid_cam, 16.0f / 9.0f, true, true), "dirty column refresh");
    check(mock.calls == 1u, "only the invalidated column is re-fetched from core");
    check(scene.frame_instances == 1u && scene.ranges[1].count == 1u,
          "felled column vanishes while neighbour keeps its far-form hysteresis");

    /* Overflow resets the whole cache so even (1, 3) is re-fetched cleanly. */
    c1->count = 0;
    mock.dirty_overflow = 1u;
    mock.calls = 0u;
    check(plants_scene_prepare(&scene, fake_core, table, &mid_cam, 16.0f / 9.0f, true, true), "overflow reset");
    check(mock.calls >= 2u, "overflow resets cache and re-fetches visible columns");
    check(scene.frame_instances == 0u, "removed neighbour vanishes after overflow reset");

    plants_scene_shutdown(&scene);
}

/* Must fail without rule: striking or felling one plant changes no form of the others in its column, whose far
   bits are by their cells and outlast its being fetched again. */
static void check_far_forms_outlast_a_refresh(const PlantMeshTable *table)
{
    mock_reset();
    MockColumn *col = mock_add_column(0, 3, 0);
    if (col == nullptr) {
        return;
    }
    col->count = 2;
    col->plants[0] = make_plant_m(2.0f, 0.0f, 24.0f, 1, 0, 0, 0);
    col->plants[1] = make_plant_m(6.0f, 0.0f, 24.0f, 0, 0, 0, 0);
    col->plants[1].cell = 1;

    PlantScene scene = {};
    opened(&scene);
    MorkCore *fake_core = (MorkCore *)&mock;
    Camera away = make_camera(0, 0, -1, 4.0f, 0.0f, 4.0f, 0.0f, 0.0f, 1.0f, 44.0f);
    check(plants_scene_prepare(&scene, fake_core, table, &away, 16.0f / 9.0f, true, true), "both far");
    check(scene.ranges[1].count == 1u && scene.ranges[PLANTS_FORMS + 1u].count == 1u, "both start in far form");

    /* The first is felled, so that the second is told in its place, within the band where a form stays. */
    col->count = 1;
    col->plants[0] = col->plants[1];
    mock.dirty[0] = (MorkColumnPos){ .cx = 0, .cz = 3 };
    mock.dirty_len = 1u;
    Camera near = make_camera(0, 0, 0, 4.0f, 0.0f, 0.0f, 0.0f, 0.0f, 1.0f, 30.0f);
    check(plants_scene_prepare(&scene, fake_core, table, &near, 16.0f / 9.0f, true, true), "one felled");
    check(scene.frame_instances == 1u && scene.ranges[1].count == 1u, "the one left stays in far form");
    plants_scene_shutdown(&scene);
}

/* Must fail without rule: a plant's instance carries the light of the world's blocks over it as the core tells it,
   unless a check run leaves it out. */
static void check_glows_are_handed_on(const PlantMeshTable *table)
{
    mock_reset();
    MockColumn *col = mock_add_column(0, 1, 0);
    if (col == nullptr) {
        return;
    }
    col->count = 1;
    col->plants[0] = make_plant_m(4.0f, 0.0f, 10.0f, 0, 0, 0, 0);
    col->plants[0].glows[0] = (MorkPlantGlow){ .at = { -300, 640, 128 }, .peak = 14, .apex = 200 };
    col->plants[0].glows[1] = (MorkPlantGlow){ .at = { 5, 6, 7 }, .peak = 3, .apex = 9 };

    PlantScene scene = {};
    opened(&scene);
    MorkCore *fake_core = (MorkCore *)&mock;
    Camera cam = make_camera(0, 0, 0, 4.0f, 1.5f, 2.0f, 0.0f, 0.0f, 1.0f, 64.0f);
    check(plants_scene_prepare(&scene, fake_core, table, &cam, 16.0f / 9.0f, true, true), "lit frame");
    const int16_t expected[MORK_PLANT_GLOWS][4] = { { -300, 640, 128, 14 + 16 * 200 }, { 5, 6, 7, 3 + 16 * 9 } };
    check(scene.frame_instances == 1u && memcmp(scene.store->sorted[0].glows, expected, sizeof expected) == 0,
          "each glow's place, most and apex are as the core has them");
    scene.leave_out_glow = true;
    check(plants_scene_prepare(&scene, fake_core, table, &cam, 16.0f / 9.0f, true, true), "darkened frame");
    const int16_t none[MORK_PLANT_GLOWS][4] = {};
    check(memcmp(scene.store->sorted[0].glows, none, sizeof none) == 0, "a darkened run leaves them out");
    plants_scene_shutdown(&scene);
}

void plants_scene_checks(void)
{
    PlantMeshTable table = {};
    if (!check(plants_mesh_table_embedded(&table), "embedded plants.bin unpacks cleanly")) {
        return;
    }
    check_embedded_meshes_and_slope_skirts(&table);
    check_non_faceted_does_nothing(&table);
    check_cold_column_retry_and_cache(&table);
    check_hysteresis_and_frustum_cull(&table);
    check_struck_meshes(&table);
    check_struck_sides(&table);
    check_struck_and_aimed(&table);
    check_glows_are_handed_on(&table);
    check_marks_are_counted_as_drawn(&table);
    check_far_forms_outlast_a_refresh(&table);
    check_far_view_reach_covers_content_limit(&table);
    check_dirty_column_invalidation_and_overflow(&table);
}
