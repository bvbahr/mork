/* Faceted-ground plants scene, procedural mesh skirt, LOD hysteresis and damage/aim shading checks
   (unit_test.h), over a mocked `mork_core_column_plants` and the embedded `plants.bin`. */

#include <math.h>
#include <string.h>

#include "plants_scene.h"
#include "sky.h"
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

static float screen_channel_u8(float linear_albedo, float shade)
{
    float lit = linear_albedo * shade;
    if (lit <= 0.0f) {
        return 0.0f;
    }
    if (lit >= 1.0f) {
        return 255.0f;
    }
    return powf(lit, 1.0f / SKY_GAMMA) * 255.0f;
}

/* Must fail without rule: damage stages 1..=3 grow a single-colour raw-material patch around the
   strike height with no darkening outside it, aim highlight leaves the patch untouched while
   glowing around it, needles and branches stay untouched, trunk heights step by >= 0.25 m, and
   every one of the 16 shapes differs from its wound by >= 30/255 in at least one channel by
   daylight (aimed and unaimed, sunny and shaded). */
static void check_wound_patch_and_aim_highlight(const PlantMeshTable *table)
{
    mock_reset();
    MockColumn *col_pines = mock_add_column(0, 1, 0);
    MockColumn *col_rocks = mock_add_column(0, 2, 0);
    if (col_pines == nullptr || col_rocks == nullptr) {
        return;
    }
    /* Four pines (shape 0) at stages 0, 1, 2, 3 plus four boulders (shape 8) at stages 0, 1, 2, 3. */
    col_pines->count = 4;
    col_pines->plants[0] = make_plant_m(1.0f, 0.0f, 10.0f, 0, 0, 0, 0);
    col_pines->plants[1] = make_plant_m(2.5f, 0.0f, 10.0f, 0, 0, 1, 0);
    col_pines->plants[2] = make_plant_m(4.0f, 0.0f, 10.0f, 0, 0, 2, 1);
    col_pines->plants[3] = make_plant_m(5.5f, 0.0f, 10.0f, 0, 0, 3, 0);
    col_rocks->count = 4;
    col_rocks->plants[0] = make_plant_m(1.0f, 0.0f, 18.0f, 8, 0, 0, 0);
    col_rocks->plants[1] = make_plant_m(2.5f, 0.0f, 18.0f, 8, 0, 1, 0);
    col_rocks->plants[2] = make_plant_m(4.0f, 0.0f, 18.0f, 8, 0, 2, 1);
    col_rocks->plants[3] = make_plant_m(5.5f, 0.0f, 18.0f, 8, 0, 3, 0);

    PlantScene scene = {};
    Camera cam = make_camera(0, 0, 0, 3.5f, 1.5f, 2.0f, 0.0f, 0.0f, 1.0f, 64.0f);
    MorkCore *fake_core = (MorkCore *)&mock;

    check(plants_scene_prepare(&scene, fake_core, table, &cam, 16.0f / 9.0f, true, true), "wound/highlight frame");
    check(scene.frame_instances == 8u && scene.frame_draws == 2u, "4 pines + 4 boulders in 2 draws");
    uint64_t expected_tris = 4u * (uint64_t)(table->entries[0].count / 3u)
                           + 4u * (uint64_t)(table->entries[(size_t)8u * PLANTS_FORMS].count / 3u);
    check(scene.frame_triangles == expected_tris, "triangle count matches 4 pines + 4 boulders");

    /* Check uploaded pine instance styles: stage 0 has 0 half-height, stages 1..3 grow by >= 0.25 m. */
    const PlantInstanceGpu *pines = &scene.store->sorted[scene.ranges[0].first];
    check(pines[0].style[1] == 0.0f && pines[0].style[3] == 0.0f, "undamaged pine uploads zero wound");
    check(fabsf(pines[1].style[1] - PLANTS_TRUNK_WOUND_MID_M) < 1e-6f, "struck pine centres wound at 1.10 m");
    check(pines[1].style[3] > 0.0f && pines[2].style[3] > pines[1].style[3] && pines[3].style[3] > pines[2].style[3],
          "pine wound half-height is positive (wood) and strictly grows across stages 1 < 2 < 3");
    for (uint32_t s = 1; s < 4u; s++) {
        float step_m = 2.0f * (pines[s].style[3] - pines[s - 1u].style[3]);
        check(step_m >= 0.25f - 1e-5f, "pine stage %u->%u height grows by >= 0.25 m (got %.3f)", s - 1u, s,
              (double)step_m);
    }
    check(pines[0].style[2] == 0.0f && pines[1].style[2] == 0.0f && pines[2].style[2] == 1.0f
              && pines[3].style[2] == 0.0f,
          "aim highlight flag reaches pine GPU instance style");

    /* Check uploaded boulder instance styles: negative half-heights (stone) growing as 1/5, 2/5, 2/3. */
    const uint32_t boulder_bucket = 8u * PLANTS_FORMS;
    const PlantInstanceGpu *rocks = &scene.store->sorted[scene.ranges[boulder_bucket].first];
    float boulder_h = table->entries[boulder_bucket].max_y;
    check(rocks[0].style[1] == 0.0f && rocks[0].style[3] == 0.0f, "undamaged boulder uploads zero wound");
    check(fabsf(rocks[1].style[1] - 0.50f * boulder_h) < 1e-5f, "struck boulder centres wound at mid-height");
    check(rocks[1].style[3] < 0.0f && rocks[2].style[3] < rocks[1].style[3] && rocks[3].style[3] < rocks[2].style[3],
          "boulder wound half-height is negative (stone) and strictly grows across stages 1 < 2 < 3");
    check(fabsf(-2.0f * rocks[1].style[3] / boulder_h - 0.20f) < 1e-4f
              && fabsf(-2.0f * rocks[2].style[3] / boulder_h - 0.40f) < 1e-4f
              && fabsf(-2.0f * rocks[3].style[3] / boulder_h - (2.0f / 3.0f)) < 1e-4f,
          "boulder wound covers 1/5, 2/5, 2/3 of rock height");
    check(rocks[2].style[2] == 1.0f && rocks[3].style[2] == 0.0f,
          "aim highlight flag reaches boulder GPU instance style");

    /* Aim highlight leaves the wound patch untouched, outside stays undarkened, and needles stay green. */
    const float bark[3] = { 0.06f, 0.04f, 0.03f };
    const float needles[3] = { 0.05f, 0.09f, 0.04f };
    const float stone[3] = { 0.18f, 0.17f, 0.15f };
    float in_un[3], in_hi[3], out_un[3], out_hi[3], needle_out[3], rock_un[3], rock_hi[3];
    plants_shade_albedo(bark, 0.0f, 0.30f, 0.0f, in_un);
    plants_shade_albedo(bark, 0.0f, 0.30f, 1.0f, in_hi);
    plants_shade_albedo(bark, 0.50f, 0.30f, 0.0f, out_un);
    plants_shade_albedo(bark, 0.50f, 0.30f, 1.0f, out_hi);
    plants_shade_albedo(needles, 0.0f, 0.30f, 0.0f, needle_out);
    plants_shade_albedo(stone, 0.0f, -0.30f, 0.0f, rock_un);
    plants_shade_albedo(stone, 0.0f, -0.30f, 1.0f, rock_hi);
    for (int c = 0; c < 3; c++) {
        check(in_un[c] == in_hi[c], "wood wound patch ignores aim highlight on channel %d", c);
        check(rock_un[c] == rock_hi[c], "rock wound patch ignores aim highlight on channel %d", c);
        check(fabsf(out_un[c] - bark[c]) < 1e-6f, "bark outside patch is never darkened on channel %d", c);
        check(out_hi[c] > out_un[c], "aim highlight brightens bark outside patch on channel %d", c);
        check(fabsf(needle_out[c] - needles[c]) < 1e-6f, "green needles are never painted raw wood on channel %d", c);
    }

    /* Across all 16 embedded shapes (full form): verify geometry clearance and >= 30/255 max-channel
       daylight contrast on every wound-zone triangle, sunny and shaded, aimed and unaimed.
       Daylight actor shares from `content/local/view.ts`: sun 0.9, sky_below 0.18, sky_above 0.38,
       sun_from (0.45, 0.80, 0.35). */
    const float sun_len = sqrtf(0.45f * 0.45f + 0.80f * 0.80f + 0.35f * 0.35f);
    const float sun_y = 0.80f / sun_len;
    const float sun_xz = hypotf(0.45f, 0.35f) / sun_len;
    const float min_scale = 0.88f;

    for (uint8_t shape = 0; shape < (uint8_t)MORK_PLANT_SHAPES; shape++) {
        bool tree = plants_shape_is_tree(shape);
        const PlantMeshEntry *e = &table->entries[(size_t)shape * PLANTS_FORMS];
        float mid = plants_wound_mid(shape, e->max_y, 1.0f);
        float half3 = plants_wound_signed_half(shape, e->max_y, 1.0f, 3u);
        float max_step = tree ? hypotf((float)PLANTS_TRUNK_EDGE_X, (float)PLANTS_TRUNK_EDGE_Z)
                              : hypotf((float)PLANTS_ROCK_EDGE_X, (float)PLANTS_ROCK_EDGE_Z) * mid;
        float lo_y = mid - fabsf(half3) - max_step;
        float hi_y = mid + fabsf(half3) + max_step;
        check(lo_y > 0.0f && hi_y < e->max_y,
              "shape %u stage-3 wound [%.3f, %.3f] stays inside (0, max_y=%.3f)", (unsigned)shape, (double)lo_y,
              (double)hi_y, (double)e->max_y);

        uint32_t checked_tris = 0;
        float worst_diff = 255.0f;
        for (uint32_t t = e->first; t < e->first + e->count; t += 3u) {
            const PlantVertex *v0 = &table->vertices[t];
            const PlantVertex *v1 = &table->vertices[t + 1u];
            const PlantVertex *v2 = &table->vertices[t + 2u];
            float tri_min_y = fminf(v0->pos[1], fminf(v1->pos[1], v2->pos[1]));
            float tri_max_y = fmaxf(v0->pos[1], fmaxf(v1->pos[1], v2->pos[1]));
            bool is_green = v0->color[1] > v0->color[0];
            if (tree && is_green) {
                /* Even at minimum visual scale (0.88), no green needle may reach down into the band. */
                check(tri_min_y * min_scale > hi_y,
                      "tree shape %u green foliage min_y %.3f stays above stage-3 wound %.3f", (unsigned)shape,
                      (double)(tri_min_y * min_scale), (double)hi_y);
                continue;
            }
            if (tri_max_y < lo_y || tri_min_y > hi_y) {
                continue;
            }
            checked_tris++;
            float hemi = 0.5f + 0.5f * v0->normal[1];
            float shade_shaded = 0.18f + (0.38f - 0.18f) * hemi;
            float n_xz = hypotf(v0->normal[0], v0->normal[2]);
            float max_direct = fmaxf(0.0f, v0->normal[1] * sun_y + n_xz * sun_xz);
            float shade_sunny = 0.90f * max_direct + shade_shaded;
            const float shades[2] = { shade_shaded, shade_sunny };
            for (int si = 0; si < 2; si++) {
                for (int aimed = 0; aimed < 2; aimed++) {
                    float base[3], patch[3];
                    plants_shade_albedo(v0->color, 999.0f, half3, (float)aimed, base);
                    plants_shade_albedo(v0->color, 0.0f, half3, (float)aimed, patch);
                    float max_ch = 0.0f;
                    for (int c = 0; c < 3; c++) {
                        float d = fabsf(screen_channel_u8(patch[c], shades[si])
                                        - screen_channel_u8(base[c], shades[si]));
                        if (d > max_ch) {
                            max_ch = d;
                        }
                    }
                    if (max_ch < worst_diff) {
                        worst_diff = max_ch;
                    }
                }
            }
        }
        check(checked_tris > 0u, "shape %u has triangles inside its stage-3 wound band", (unsigned)shape);
        check(worst_diff >= 30.0f,
              "shape %u daylight patch contrast >= 30/255 across all triangles/lighting/aim (worst %.2f)",
              (unsigned)shape, (double)worst_diff);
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
    check_wound_patch_and_aim_highlight(&table);
    check_far_view_reach_covers_content_limit(&table);
    check_dirty_column_invalidation_and_overflow(&table);
    plants_mesh_table_free(&table, &verts);
}
