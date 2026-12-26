/* Faceted-ground plants scene, procedural mesh skirt, LOD hysteresis and damage/aim shading checks
   (unit_test.h), over a mocked `mork_core_column_plants` and the embedded `plants.bin`. */

#include <math.h>
#include <string.h>

#include "plants_scene.h"
#include "test_check.h"
#include "unit_test.h"

constexpr uint32_t MOCK_COLUMNS_CAP = 16;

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
        .steep = 512,
        .look = look,
        .shape = shape,
        .cell = 0,
        .large = 0,
        .damage_stage = damage_stage,
        .highlighted = highlighted,
    };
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
        check(e->count > 0u && e->count % 3u == 0u, "shape %u form %u has whole triangles", shape, form);
        float required_depth = -(e->base_reach + 0.25f);
        check(e->min_y <= required_depth,
              "shape %u form %u skirt min_y %.3f reaches below 45-deg slope depth %.3f (base_reach %.3f)",
              shape, form, (double)e->min_y, (double)required_depth, (double)e->base_reach);
        uint32_t skirt_verts = 0;
        float max_skirt_reach = 0.0f;
        for (uint32_t i = e->first; i < e->first + e->count; i++) {
            const PlantVertex *v = &table->vertices[i];
            float nlen = sqrtf(v->normal[0] * v->normal[0] + v->normal[1] * v->normal[1]
                               + v->normal[2] * v->normal[2]);
            check(fabsf(nlen - 1.0f) < 1e-2f, "shape %u form %u vertex %u has unit normal", shape, form, i);
            for (int c = 0; c < 4; c++) {
                check(v->color[c] >= 0.0f && v->color[c] <= 1.0f,
                      "shape %u form %u vertex %u colour channel %d in [0,1]", shape, form, i, c);
            }
            if (v->pos[1] <= required_depth + 1e-3f) {
                skirt_verts++;
                float r = hypotf(v->pos[0], v->pos[2]);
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
    Camera cam = make_camera(0, 0, 0, 4.0f, 2.0f, 2.0f, 0.0f, 0.0f, 1.0f, 64.0f);
    MorkCore *fake_core = (MorkCore *)&mock;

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

/* Must fail without rule: damage stages 1..=3 darken the drawn albedo monotonically and aim
   highlight brightens it visibly, both in the uploaded instance style vector and in the shared
   shading function matching the fragment shader. */
static void check_damage_darken_and_aim_highlight(const PlantMeshTable *table)
{
    mock_reset();
    MockColumn *col = mock_add_column(0, 1, 0);
    if (col == nullptr) {
        return;
    }
    col->count = 4;
    col->plants[0] = make_plant_m(1.5f, 0.0f, 10.0f, 0, 0, 0, 0);
    col->plants[1] = make_plant_m(3.0f, 0.0f, 10.0f, 0, 0, 1, 0);
    col->plants[2] = make_plant_m(4.5f, 0.0f, 10.0f, 0, 0, 3, 0);
    col->plants[3] = make_plant_m(6.0f, 0.0f, 10.0f, 0, 0, 2, 1);

    PlantScene scene = {};
    Camera cam = make_camera(0, 0, 0, 4.0f, 1.5f, 2.0f, 0.0f, 0.0f, 1.0f, 64.0f);
    MorkCore *fake_core = (MorkCore *)&mock;

    check(plants_scene_prepare(&scene, fake_core, table, &cam, 16.0f / 9.0f, true, true), "damage/highlight frame");
    check(scene.frame_instances == 4u && scene.frame_draws == 1u, "4 instances of shape 0 in 1 draw");
    uint64_t expected_tris = 4u * (uint64_t)(table->entries[0].count / 3u);
    check(scene.frame_triangles == expected_tris, "triangle count matches 4 * bucket triangles");

    const PlantInstanceGpu *inst = &scene.store->sorted[scene.ranges[0].first];
    check(inst[0].style[1] > inst[1].style[1] && inst[1].style[1] > inst[3].style[1]
              && inst[3].style[1] > inst[2].style[1],
          "instance darken factor strictly decreases with damage stages 0 > 1 > 2 > 3");
    check(inst[0].style[2] == 0.0f && inst[1].style[2] == 0.0f && inst[2].style[2] == 0.0f
              && inst[3].style[2] == 1.0f,
          "aim highlight flag reaches GPU instance style");

    const float bark[3] = { 0.40f, 0.25f, 0.15f };
    float un[4][3], hi[4][3];
    for (uint8_t stage = 0; stage < 4u; stage++) {
        plants_shade_albedo(bark, plants_darken_factor(stage), 0.0f, un[stage]);
        plants_shade_albedo(bark, plants_darken_factor(stage), 1.0f, hi[stage]);
    }
    for (int c = 0; c < 3; c++) {
        check(fabsf(un[0][c] - bark[c]) < 1e-6f, "stage 0 unhighlighted preserves albedo[%d]", c);
        check(un[0][c] > un[1][c] && un[1][c] > un[2][c] && un[2][c] > un[3][c],
              "damage stages strictly darken channel %d", c);
        check(hi[0][c] > hi[1][c] && hi[1][c] > hi[2][c] && hi[2][c] > hi[3][c],
              "aimed damage stages strictly darken channel %d", c);
        check(hi[0][c] > un[0][c] && hi[2][c] > un[2][c] && hi[3][c] > un[3][c],
              "aim highlight strictly brightens channel %d", c);
        for (uint8_t stage = 1; stage < 4u; stage++) {
            float scaled = hi[0][c] * plants_darken_factor(stage);
            check(fabsf(hi[stage][c] - scaled) < 1e-6f,
                  "darkening follows aim highlight at stage %u channel %d", stage, c);
        }
    }
    /* Darkest shaded daylight bark (~39/255 unaimed, ~95/255 aimed) must drop >= 12/255 per stage
       under the shader's gamma-2.2 display curve, both aimed and unaimed. */
    const float dark_r = powf(39.0f / 255.0f, 2.2f);
    const float dark_bark[3] = { dark_r, dark_r * 0.7f, dark_r * 0.5f };
    for (int aimed = 0; aimed < 2; aimed++) {
        float prev_px = 0.0f;
        for (uint8_t stage = 0; stage < 4u; stage++) {
            float out[3];
            plants_shade_albedo(dark_bark, plants_darken_factor(stage), (float)aimed, out);
            float px = powf(out[0], 1.0f / 2.2f) * 255.0f;
            if (stage > 0u) {
                check(prev_px - px >= 12.0f,
                      "darkest bark aimed=%d stage %u->%u drops >= 12/255 (got %.2f)", aimed, stage - 1u, stage,
                      (double)(prev_px - px));
            }
            prev_px = px;
        }
    }

    plants_scene_shutdown(&scene);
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

void plants_scene_checks(void)
{
    PlantMeshTable table = {};
    PlantVertex *verts = nullptr;
    if (!check(plants_mesh_table_embedded(&table, &verts), "embedded plants.bin unpacks cleanly")) {
        return;
    }
    check_embedded_meshes_and_slope_skirts(&table);
    check_non_faceted_does_nothing(&table);
    check_cold_column_retry_and_cache(&table);
    check_hysteresis_and_frustum_cull(&table);
    check_damage_darken_and_aim_highlight(&table);
    check_far_view_reach_covers_content_limit(&table);
    check_dirty_column_invalidation_and_overflow(&table);
    plants_mesh_table_free(&table, &verts);
}
