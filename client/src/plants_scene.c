#include "plants_scene.h"

#include <inttypes.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

extern const unsigned char plants_meshes_bin[];
extern const size_t plants_meshes_bin_bytes;

constexpr size_t PLANTS_HEADER_BYTES = 20;
constexpr size_t PLANTS_ENTRY_BYTES = 24;
constexpr size_t PLANTS_VERTEX_FLOATS = 10;
constexpr size_t PLANTS_VERTEX_BYTES = PLANTS_VERTEX_FLOATS * sizeof(float);
static_assert(PLANTS_VERTEX_BYTES == sizeof(PlantVertex), "packed vertex byte size");
static_assert((PLANTS_SIDE & (PLANTS_SIDE - 1u)) == 0u, "cache side must be a power of two");

static uint32_t read_u32_le(const unsigned char *p)
{
    return (uint32_t)p[0] | ((uint32_t)p[1] << 8u) | ((uint32_t)p[2] << 16u) | ((uint32_t)p[3] << 24u);
}

static float read_f32_le(const unsigned char *p)
{
    uint32_t bits = read_u32_le(p);
    float value = 0.0f;
    memcpy(&value, &bits, sizeof value);
    return value;
}

bool plants_mesh_table_unpack(const unsigned char *bytes, size_t len, PlantMeshTable *out, PlantVertex **vertices_out)
{
    *out = (PlantMeshTable){};
    *vertices_out = nullptr;
    constexpr size_t table_bytes = PLANTS_HEADER_BYTES + (size_t)PLANTS_BUCKETS * PLANTS_ENTRY_BYTES;
    if (bytes == nullptr || len < table_bytes) {
        fprintf(stderr, "plants: mesh bundle is truncated\n");
        return false;
    }
    uint32_t magic = read_u32_le(bytes + 0);
    uint32_t version = read_u32_le(bytes + 4);
    uint32_t shapes = read_u32_le(bytes + 8);
    uint32_t forms = read_u32_le(bytes + 12);
    uint32_t vertex_count = read_u32_le(bytes + 16);
    if (magic != PLANTS_BIN_MAGIC || version != PLANTS_BIN_VERSION || shapes != (uint32_t)MORK_PLANT_SHAPES
        || forms != PLANTS_FORMS || vertex_count == 0u) {
        fprintf(stderr, "plants: mesh bundle header is invalid\n");
        return false;
    }
    size_t expected_bytes = table_bytes + (size_t)vertex_count * PLANTS_VERTEX_BYTES;
    if (len != expected_bytes) {
        fprintf(stderr, "plants: mesh bundle size %zu does not match expected %zu\n", len, expected_bytes);
        return false;
    }
    for (uint32_t b = 0; b < PLANTS_BUCKETS; b++) {
        const unsigned char *p = bytes + PLANTS_HEADER_BYTES + (size_t)b * PLANTS_ENTRY_BYTES;
        PlantMeshEntry entry = {
            .first = read_u32_le(p + 0),
            .count = read_u32_le(p + 4),
            .radius = read_f32_le(p + 8),
            .min_y = read_f32_le(p + 12),
            .max_y = read_f32_le(p + 16),
            .base_reach = read_f32_le(p + 20),
        };
        if (entry.count == 0u || entry.count % 3u != 0u || entry.first > vertex_count
            || entry.count > vertex_count - entry.first || !(entry.radius > 0.0f) || !(entry.min_y < entry.max_y)
            || !(entry.base_reach > 0.0f)) {
            fprintf(stderr, "plants: mesh bucket %" PRIu32 " has invalid bounds\n", b);
            return false;
        }
        out->entries[b] = entry;
    }
    PlantVertex *verts = calloc((size_t)vertex_count, sizeof *verts);
    if (verts == nullptr) {
        fprintf(stderr, "plants: out of memory unpacking %" PRIu32 " vertices\n", vertex_count);
        *out = (PlantMeshTable){};
        return false;
    }
    const unsigned char *src = bytes + table_bytes;
    for (uint32_t i = 0; i < vertex_count; i++) {
        const unsigned char *v = src + (size_t)i * PLANTS_VERTEX_BYTES;
        verts[i] = (PlantVertex){
            .pos = { read_f32_le(v + 0), read_f32_le(v + 4), read_f32_le(v + 8) },
            .normal = { read_f32_le(v + 12), read_f32_le(v + 16), read_f32_le(v + 20) },
            .color = { read_f32_le(v + 24), read_f32_le(v + 28), read_f32_le(v + 32), read_f32_le(v + 36) },
        };
    }
    out->vertices = verts;
    out->vertex_count = vertex_count;
    *vertices_out = verts;
    return true;
}

bool plants_mesh_table_embedded(PlantMeshTable *out, PlantVertex **vertices_out)
{
    /* The landscape colours' trial (never merged): another palette's plants, as build.sh leaves them beside this one's. */
    const char *path = getenv("MORK_LOOK_PLANTS");
    if (path != nullptr && path[0] != '\0') {
        FILE *file = fopen(path, "rb");
        size_t room = plants_meshes_bin_bytes + 1;
        unsigned char *bytes = file != nullptr ? malloc(room) : nullptr;
        size_t len = bytes != nullptr ? fread(bytes, 1, room, file) : 0;
        bool ok = len > 0 && plants_mesh_table_unpack(bytes, len, out, vertices_out);
        if (!ok) {
            fprintf(stderr, "plants: %s holds no plants\n", path);
        }
        free(bytes);
        if (file != nullptr) {
            (void)fclose(file);
        }
        return ok;
    }
    return plants_mesh_table_unpack(plants_meshes_bin, plants_meshes_bin_bytes, out, vertices_out);
}

void plants_mesh_table_free(PlantMeshTable *table, PlantVertex **vertices)
{
    if (vertices != nullptr) {
        free(*vertices);
        *vertices = nullptr;
    }
    if (table != nullptr) {
        *table = (PlantMeshTable){};
    }
}

bool plants_shape_is_tree(uint8_t shape)
{
    return shape < 5u || (shape >= 9u && shape < 12u);
}

float plants_wound_mid(uint8_t shape, float full_max_y, float scale)
{
    if (plants_shape_is_tree(shape)) {
        return PLANTS_TRUNK_WOUND_MID_M;
    }
    return 0.50f * full_max_y * scale;
}

float plants_wound_signed_half(uint8_t shape, float full_max_y, float scale, uint8_t damage_stage)
{
    if (damage_stage == 0u) {
        return 0.0f;
    }
    uint8_t clamped = damage_stage < 4u ? damage_stage : 3u;
    if (plants_shape_is_tree(shape)) {
        /* Trunk band heights 0.25 m, 0.60 m, 1.10 m at stages 1, 2, 3. */
        static const float TRUNK_HALF_M[4] = { 0.0f, 0.125f, 0.30f, 0.55f };
        return TRUNK_HALF_M[clamped];
    }
    /* Rock band shares 1/5, 2/5, 2/3 of scaled height at stages 1, 2, 3 (negative sign marks stone). */
    static const float ROCK_HALF_SHARE[4] = { 0.0f, 0.10f, 0.20f, 1.0f / 3.0f };
    return -(ROCK_HALF_SHARE[clamped] * full_max_y * scale);
}

float plants_wound_edge_step(const float normal[static 3], float wound_mid, float wound_signed_half)
{
    if (wound_signed_half > 0.0f) {
        return normal[0] * (float)PLANTS_TRUNK_EDGE_X - normal[2] * (float)PLANTS_TRUNK_EDGE_Z;
    }
    return (normal[0] * (float)PLANTS_ROCK_EDGE_X - normal[2] * (float)PLANTS_ROCK_EDGE_Z) * wound_mid;
}

void plants_shade_albedo(const float albedo[static 3], float wound_rel, float wound_signed_half, float highlight,
                         float out[static 3])
{
    static const float WOUND_COLOURS[2][3] = {
        { (float)PLANTS_WOUND_WOOD_R, (float)PLANTS_WOUND_WOOD_G, (float)PLANTS_WOUND_WOOD_B },
        { (float)PLANTS_WOUND_ROCK_R, (float)PLANTS_WOUND_ROCK_G, (float)PLANTS_WOUND_ROCK_B },
    };
    static const float HIGHLIGHT_COLOUR[3] = {
        (float)PLANTS_HIGHLIGHT_R,
        (float)PLANTS_HIGHLIGHT_G,
        (float)PLANTS_HIGHLIGHT_B,
    };
    float half_h = fabsf(wound_signed_half);
    if (half_h > 0.0f && (wound_signed_half < 0.0f || albedo[0] >= albedo[1]) && fabsf(wound_rel) <= half_h) {
        const float *raw = WOUND_COLOURS[wound_signed_half > 0.0f ? 0 : 1];
        out[0] = raw[0];
        out[1] = raw[1];
        out[2] = raw[2];
        return;
    }
    float t = highlight < 0.0f ? 0.0f : (highlight > 1.0f ? 1.0f : highlight);
    float blend = t * (float)PLANTS_HIGHLIGHT_BLEND;
    for (int c = 0; c < 3; c++) {
        out[c] = albedo[c] + (HIGHLIGHT_COLOUR[c] - albedo[c]) * blend;
    }
}

void plants_scene_invalidate(PlantScene *scene, int32_t cx, int32_t cz)
{
    if (scene->store == nullptr) {
        return;
    }
    uint32_t sx = (uint32_t)cx & (PLANTS_SIDE - 1u);
    uint32_t sz = (uint32_t)cz & (PLANTS_SIDE - 1u);
    PlantColumnSlot *slot = &scene->store->cache[(size_t)sz * PLANTS_SIDE + sx];
    if (slot->valid != 0u && slot->cx == cx && slot->cz == cz) {
        slot->valid = 0u;
        slot->count = 0u;
        slot->far_mask = 0u;
    }
}

void plants_scene_reset(PlantScene *scene)
{
    if (scene->store != nullptr) {
        memset(scene->store->cache, 0, sizeof scene->store->cache);
    }
    memset(scene->ranges, 0, sizeof scene->ranges);
    scene->frame_instances = 0;
    scene->frame_draws = 0;
    scene->frame_triangles = 0;
    scene->frame_cold_columns = 0;
}

void plants_scene_clear_stats(PlantScene *scene)
{
    scene->frames = 0;
    scene->total_instances = 0;
    scene->total_triangles = 0;
    scene->total_draws = 0;
    scene->peak_instances = 0;
    scene->peak_triangles = 0;
    scene->peak_draws = 0;
}

void plants_scene_shutdown(PlantScene *scene)
{
    free(scene->store);
    *scene = (PlantScene){};
}

bool plants_scene_prepare(PlantScene *scene, MorkCore *core, const PlantMeshTable *meshes, const Camera *camera,
                          float aspect, bool faceted, bool fetch_from_core)
{
    memset(scene->ranges, 0, sizeof scene->ranges);
    scene->frame_instances = 0;
    scene->frame_draws = 0;
    scene->frame_triangles = 0;
    scene->frame_cold_columns = 0;
    if (!faceted) {
        return true;
    }
    if (meshes == nullptr || camera == nullptr) {
        return false;
    }
    if (scene->store == nullptr) {
        scene->store = calloc(1, sizeof *scene->store);
        if (scene->store == nullptr) {
            fprintf(stderr, "plants: out of memory allocating scene store\n");
            return false;
        }
    }

    if (fetch_from_core && core != nullptr) {
        MorkColumnPos dirty[64] = {};
        uint32_t dirty_count = 0;
        uint8_t overflow = 0;
        MorkResult dres = mork_core_drain_dirty_plant_columns(core, dirty, 64u, &dirty_count, &overflow);
        if (dres != MorkResult_Ok) {
            fprintf(stderr, "plants: the core gave an error draining dirty plant columns (result %u)\n",
                    (unsigned)dres);
            return false;
        }
        if (overflow != 0u) {
            plants_scene_reset(scene);
        } else {
            for (uint32_t i = 0; i < dirty_count && i < 64u; i++) {
                plants_scene_invalidate(scene, dirty[i].cx, dirty[i].cz);
            }
        }
    }

    Frustum frustum;
    camera_frustum(camera, aspect, &frustum);

    float far_m = camera->far > 0.0f ? camera->far : 0.0f;
    constexpr int32_t max_reach = (int32_t)(PLANTS_SIDE / 2u) - 1;
    int32_t reach = (int32_t)ceilf((far_m + 6.0f) / (float)MORK_CHUNK_EDGE_METRES);
    if (reach < 0) {
        reach = 0;
    } else if (reach > max_reach) {
        fprintf(stderr, "plants: view reach %d chunks exceeds cache capacity %d\n", reach, max_reach);
        return false;
    }

    constexpr int64_t chunk_q = (int64_t)MORK_CHUNK_EDGE_VOXELS * (int64_t)MORK_PLANT_Q;
    constexpr float metres_per_q = (float)MORK_CHUNK_EDGE_METRES / (float)chunk_q;
    constexpr float two_pi = 6.28318530717958647692f;
    constexpr float far_sq = PLANTS_FAR_BEYOND_M * PLANTS_FAR_BEYOND_M;
    constexpr float full_sq = PLANTS_FULL_WITHIN_M * PLANTS_FULL_WITHIN_M;
    constexpr float col_pad = 4.5f;
    constexpr float world_y_bound = (float)MORK_WORLD_HEIGHT_METRES;

    int32_t eye_cx = camera->eye.chunk[0];
    int32_t eye_cy = camera->eye.chunk[1];
    int32_t eye_cz = camera->eye.chunk[2];

    uint32_t bucket_counts[PLANTS_BUCKETS] = {};
    uint32_t raw_count = 0;

    for (int32_t dz = -reach; dz <= reach; dz++) {
        int32_t cz = eye_cz + dz;
        float col_z0 = (float)((int64_t)dz * MORK_CHUNK_EDGE_METRES) - camera->eye.offset[2];
        for (int32_t dx = -reach; dx <= reach; dx++) {
            int32_t cx = eye_cx + dx;
            float col_x0 = (float)((int64_t)dx * MORK_CHUNK_EDGE_METRES) - camera->eye.offset[0];
            float col_low[3] = { col_x0 - col_pad, -world_y_bound, col_z0 - col_pad };
            float col_high[3] = { col_x0 + (float)MORK_CHUNK_EDGE_METRES + col_pad, world_y_bound,
                                  col_z0 + (float)MORK_CHUNK_EDGE_METRES + col_pad };
            if (!frustum_may_see(&frustum, col_low, col_high)) {
                continue;
            }

            uint32_t sx = (uint32_t)cx & (PLANTS_SIDE - 1u);
            uint32_t sz = (uint32_t)cz & (PLANTS_SIDE - 1u);
            PlantColumnSlot *slot = &scene->store->cache[(size_t)sz * PLANTS_SIDE + sx];
            if (slot->valid == 0u || slot->cx != cx || slot->cz != cz) {
                if (!fetch_from_core || core == nullptr) {
                    continue;
                }
                MorkPlantInstance fetched[MORK_COLUMN_PLANTS] = {};
                uint32_t count = 0;
                uint8_t ready = 0;
                MorkResult res = mork_core_column_plants(core, cx, cz, fetched, &count, &ready);
                if (res != MorkResult_Ok) {
                    fprintf(stderr, "plants: the core gave an error for column (%" PRId32 ", %" PRId32 ") (result %u)\n",
                            cx, cz, (unsigned)res);
                    return false;
                }
                if (ready == 0u) {
                    scene->frame_cold_columns++;
                    continue;
                }
                if (count > MORK_COLUMN_PLANTS) {
                    count = MORK_COLUMN_PLANTS;
                }
                slot->cx = cx;
                slot->cz = cz;
                slot->valid = 1u;
                slot->count = (uint8_t)count;
                slot->far_mask = 0u;
                if (count > 0u) {
                    memcpy(slot->plants, fetched, (size_t)count * sizeof *fetched);
                }
            }

            for (uint32_t i = 0; i < slot->count; i++) {
                const MorkPlantInstance *p = &slot->plants[i];
                if (p->shape >= (uint8_t)MORK_PLANT_SHAPES) {
                    continue;
                }
                float px = (float)(p->at_q[0] - (int64_t)eye_cx * chunk_q) * metres_per_q - camera->eye.offset[0];
                float py = (float)(p->height_q - (int64_t)eye_cy * chunk_q) * metres_per_q - camera->eye.offset[1];
                float pz = (float)(p->at_q[1] - (int64_t)eye_cz * chunk_q) * metres_per_q - camera->eye.offset[2];

                float dist_sq = px * px + py * py + pz * pz;
                uint8_t bit = (uint8_t)(1u << i);
                bool was_far = (slot->far_mask & bit) != 0u;
                bool is_far = was_far ? (dist_sq >= full_sq) : (dist_sq > far_sq);
                if (is_far) {
                    slot->far_mask |= bit;
                } else {
                    slot->far_mask &= (uint8_t)~bit;
                }

                uint32_t bucket = (uint32_t)p->shape * PLANTS_FORMS + (is_far ? 1u : 0u);
                const PlantMeshEntry *mesh = &meshes->entries[bucket];
                /* Smallest scale (0.88) matches MIN_PLANT_SCALE_PERCENT in core/src/world/plants/place.rs. */
                float scale = 1.0f - 0.12f * (float)(p->look & 63u) / 63.0f;
                float rad = mesh->radius * scale;
                float low[3] = { px - rad, py + mesh->min_y * scale, pz - rad };
                float high[3] = { px + rad, py + mesh->max_y * scale, pz + rad };
                if (!frustum_may_see(&frustum, low, high)) {
                    continue;
                }
                if (raw_count >= PLANTS_MAX_INSTANCES) {
                    continue;
                }
                float yaw = (float)(p->look >> 6u) * (two_pi / 1024.0f);
                const PlantMeshEntry *full_mesh = &meshes->entries[(size_t)p->shape * PLANTS_FORMS];
                float wound_mid = p->damage_stage != 0u ? plants_wound_mid(p->shape, full_mesh->max_y, scale) : 0.0f;
                float wound_half = plants_wound_signed_half(p->shape, full_mesh->max_y, scale, p->damage_stage);
                float highlight = p->highlighted != 0u ? 1.0f : 0.0f;
                scene->store->raw[raw_count] = (PlantInstanceGpu){
                    .place = { px, py, pz, yaw },
                    .style = { scale, wound_mid, highlight, wound_half },
                };
                scene->store->raw_bucket[raw_count] = (uint8_t)bucket;
                bucket_counts[bucket]++;
                raw_count++;
            }
        }
    }

    uint32_t cursor[PLANTS_BUCKETS];
    uint32_t offset = 0;
    uint32_t draws = 0;
    uint64_t triangles = 0;
    for (uint32_t b = 0; b < PLANTS_BUCKETS; b++) {
        scene->ranges[b] = (PlantBucketRange){ .first = offset, .count = bucket_counts[b] };
        cursor[b] = offset;
        offset += bucket_counts[b];
        if (bucket_counts[b] > 0u) {
            draws++;
            triangles += (uint64_t)bucket_counts[b] * (uint64_t)(meshes->entries[b].count / 3u);
        }
    }
    for (uint32_t k = 0; k < raw_count; k++) {
        uint8_t b = scene->store->raw_bucket[k];
        scene->store->sorted[cursor[b]++] = scene->store->raw[k];
    }

    scene->frame_instances = raw_count;
    scene->frame_draws = draws;
    scene->frame_triangles = triangles;
    scene->frames++;
    scene->total_instances += raw_count;
    scene->total_triangles += triangles;
    scene->total_draws += draws;
    if (raw_count > scene->peak_instances) {
        scene->peak_instances = raw_count;
    }
    if (triangles > scene->peak_triangles) {
        scene->peak_triangles = triangles;
    }
    if (draws > scene->peak_draws) {
        scene->peak_draws = draws;
    }
    return true;
}

void plants_scene_report(const PlantScene *scene)
{
    if (scene->frames == 0u) {
        return;
    }
    uint64_t mean_inst = scene->total_instances / scene->frames;
    uint64_t mean_tris = scene->total_triangles / scene->frames;
    uint64_t mean_draws = scene->total_draws / scene->frames;
    printf("plants: %" PRIu64 " frames, instances mean %" PRIu64 " peak %" PRIu32
           ", triangles mean %" PRIu64 " peak %" PRIu64 ", draws mean %" PRIu64 " peak %" PRIu64 "\n",
           scene->frames, mean_inst, scene->peak_instances, mean_tris, scene->peak_triangles, mean_draws,
           scene->peak_draws);
    fflush(stdout);
}
