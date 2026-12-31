#include "plants_scene.h"

#include <inttypes.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

extern const unsigned char plants_meshes_bin[];
extern const size_t plants_meshes_bin_bytes;

constexpr size_t PLANTS_HEADER_BYTES = 32;
constexpr size_t PLANTS_ENTRY_BYTES = 24;
constexpr size_t PLANTS_RANGE_BYTES = 8;
/* The bundle is little-endian, and its vertices and indices go to the GPU as they are. */
static_assert(__BYTE_ORDER__ == __ORDER_LITTLE_ENDIAN__, "the plants' bundle is read in place");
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

static PlantMeshRange read_range(const unsigned char *p)
{
    return (PlantMeshRange){ .first = read_u32_le(p), .count = read_u32_le(p + 4) };
}

/* Whether a range is whole triangles within the bundle's indices. */
static bool range_fits(PlantMeshRange range, uint32_t index_count)
{
    return range.count % 3u == 0u && range.first <= index_count && range.count <= index_count - range.first;
}

bool plants_mesh_table_read(const unsigned char *bytes, size_t len, PlantMeshTable *out)
{
    *out = (PlantMeshTable){};
    constexpr size_t struck_at = PLANTS_HEADER_BYTES + (size_t)PLANTS_BUCKETS * PLANTS_ENTRY_BYTES;
    constexpr size_t struck_ranges = 1 + (size_t)MORK_CRACK_STAGES * MORK_PLANT_SIDES;
    constexpr size_t vertices_at = struck_at + (size_t)MORK_PLANT_SHAPES * struck_ranges * PLANTS_RANGE_BYTES;
    if (bytes == nullptr || len < vertices_at) {
        fprintf(stderr, "plants: mesh bundle is truncated\n");
        return false;
    }
    const uint32_t wanted[] = { PLANTS_BIN_MAGIC, PLANTS_BIN_VERSION, MORK_PLANT_SHAPES, PLANTS_FORMS };
    for (size_t i = 0; i < sizeof wanted / sizeof *wanted; i++) {
        if (read_u32_le(bytes + i * 4) != wanted[i]) {
            fprintf(stderr, "plants: mesh bundle header is invalid\n");
            return false;
        }
    }
    uint32_t vertex_count = read_u32_le(bytes + 16);
    uint32_t index_count = read_u32_le(bytes + 20);
    if (read_u32_le(bytes + 24) != MORK_CRACK_STAGES || read_u32_le(bytes + 28) != MORK_PLANT_SIDES) {
        fprintf(stderr, "plants: the mesh bundle was made for other stages or sides of damage\n");
        return false;
    }
    size_t indices_at = vertices_at + (size_t)vertex_count * sizeof(PlantVertex);
    size_t expected_bytes = indices_at + (size_t)index_count * sizeof(uint32_t);
    if (vertex_count == 0u || len != expected_bytes) {
        fprintf(stderr, "plants: mesh bundle size %zu does not match expected %zu\n", len, expected_bytes);
        return false;
    }
    for (uint32_t i = 0; i < index_count; i++) {
        if (read_u32_le(bytes + indices_at + (size_t)i * sizeof(uint32_t)) >= vertex_count) {
            fprintf(stderr, "plants: mesh index %" PRIu32 " names no vertex\n", i);
            return false;
        }
    }
    PlantMeshTable table = {
        .vertices = bytes + vertices_at,
        .indices = bytes + indices_at,
        .vertex_count = vertex_count,
        .index_count = index_count,
    };
    for (uint32_t b = 0; b < PLANTS_BUCKETS; b++) {
        const unsigned char *p = bytes + PLANTS_HEADER_BYTES + (size_t)b * PLANTS_ENTRY_BYTES;
        PlantMeshEntry entry = {
            .mesh = read_range(p),
            .radius = read_f32_le(p + 8),
            .min_y = read_f32_le(p + 12),
            .max_y = read_f32_le(p + 16),
            .base_reach = read_f32_le(p + 20),
        };
        if (entry.mesh.count == 0u || !range_fits(entry.mesh, index_count) || !(entry.radius > 0.0f)
            || !(entry.min_y < entry.max_y) || !(entry.base_reach > 0.0f)) {
            fprintf(stderr, "plants: mesh bucket %" PRIu32 " has invalid bounds\n", b);
            return false;
        }
        table.entries[b] = entry;
    }
    const unsigned char *at = bytes + struck_at;
    for (uint32_t shape = 0; shape < MORK_PLANT_SHAPES; shape++) {
        table.rests[shape] = read_range(at);
        at += PLANTS_RANGE_BYTES;
        bool fits = range_fits(table.rests[shape], index_count);
        for (uint32_t stage = 0; stage < MORK_CRACK_STAGES; stage++) {
            for (uint32_t side = 0; side < MORK_PLANT_SIDES; side++) {
                PlantMeshRange wound = read_range(at);
                at += PLANTS_RANGE_BYTES;
                /* A stage that shows nothing would be a blow that did nothing. */
                fits = fits && wound.count > 0u && range_fits(wound, index_count);
                table.wounds[shape][stage][side] = wound;
            }
        }
        if (!fits) {
            fprintf(stderr, "plants: shape %" PRIu32 " struck has invalid bounds\n", shape);
            return false;
        }
    }
    *out = table;
    return true;
}

bool plants_mesh_table_embedded(PlantMeshTable *out)
{
    /* The light's trial (never merged): the plants of another palette, as tools/plants/gen.mjs writes them. The table
       reads its bytes in place, so they stay for as long as the client runs. */
    static unsigned char *other = nullptr;
    const char *path = getenv("MORK_LOOK_PLANTS");
    if (path != nullptr && path[0] != '\0') {
        FILE *file = fopen(path, "rb");
        size_t room = plants_meshes_bin_bytes + 1;
        other = other == nullptr ? malloc(room) : other;
        size_t len = file != nullptr && other != nullptr ? fread(other, 1, room, file) : 0;
        if (file != nullptr) {
            (void)fclose(file);
        }
        bool read = len > 0 && plants_mesh_table_read(other, len, out);
        if (!read) {
            fprintf(stderr, "plants: MORK_LOOK_PLANTS' %s holds no plants\n", path);
        }
        return read;
    }
    return plants_mesh_table_read(plants_meshes_bin, plants_meshes_bin_bytes, out);
}

bool plants_scene_open(PlantScene *scene)
{
    if (scene->store == nullptr) {
        scene->store = calloc(1, sizeof *scene->store);
    }
    if (scene->store == nullptr) {
        fprintf(stderr, "plants: out of memory allocating scene store\n");
        return false;
    }
    return true;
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
    }
}

static void clear_frame(PlantScene *scene)
{
    memset(scene->ranges, 0, sizeof scene->ranges);
    scene->struck_count = 0;
    scene->struck_first = 0;
    scene->aimed = (PlantAimed){};
    scene->frame_instances = 0;
    scene->frame_draws = 0;
    scene->frame_triangles = 0;
    scene->frame_cold_columns = 0;
}

void plants_scene_reset(PlantScene *scene)
{
    if (scene->store != nullptr) {
        memset(scene->store->cache, 0, sizeof scene->store->cache);
    }
    clear_frame(scene);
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
    clear_frame(scene);
    if (!faceted) {
        return true;
    }
    if (meshes == nullptr || camera == nullptr) {
        return false;
    }
    if (scene->store == nullptr) {
        fprintf(stderr, "plants: a frame was asked for before the scene was opened\n");
        return false;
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
    PlantInstanceGpu struck_at[PLANTS_MAX_STRUCK];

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
                if (slot->cx != cx || slot->cz != cz) {
                    slot->far_mask = 0u;
                }
                slot->cx = cx;
                slot->cz = cz;
                slot->valid = 1u;
                slot->count = (uint8_t)count;
                if (count > 0u) {
                    memcpy(slot->plants, fetched, (size_t)count * sizeof *fetched);
                }
            }

            for (uint32_t i = 0; i < slot->count; i++) {
                const MorkPlantInstance *p = &slot->plants[i];
                if (p->shape >= (uint8_t)MORK_PLANT_SHAPES || p->cell >= (uint8_t)MORK_COLUMN_PLANTS) {
                    continue;
                }
                float px = (float)(p->at_q[0] - (int64_t)eye_cx * chunk_q) * metres_per_q - camera->eye.offset[0];
                float py = (float)(p->height_q - (int64_t)eye_cy * chunk_q) * metres_per_q - camera->eye.offset[1];
                float pz = (float)(p->at_q[1] - (int64_t)eye_cz * chunk_q) * metres_per_q - camera->eye.offset[2];

                float dist_sq = px * px + py * py + pz * pz;
                uint8_t bit = (uint8_t)(1u << p->cell);
                bool was_far = (slot->far_mask & bit) != 0u;
                bool is_far = was_far ? (dist_sq >= full_sq) : (dist_sq > far_sq);
                if (is_far) {
                    slot->far_mask |= bit;
                } else {
                    slot->far_mask &= (uint8_t)~bit;
                }

                bool struck = p->damage_stage != 0u && p->damage_stage <= MORK_CRACK_STAGES
                           && p->damage_side < MORK_PLANT_SIDES && scene->struck_count < PLANTS_MAX_STRUCK;
                /* A struck one has no far form, and keeps the full one it was broken from at any distance. */
                uint32_t bucket = (uint32_t)p->shape * PLANTS_FORMS + (is_far && !struck ? 1u : 0u);
                const PlantMeshEntry *mesh = &meshes->entries[bucket];
                /* Smallest scale (0.88) matches MIN_PLANT_SCALE_PERCENT in core/src/world/plants/place.rs. */
                float scale = 1.0f - 0.12f * (float)(p->look & 63u) / 63.0f;
                float rad = mesh->radius * scale;
                float low[3] = { px - rad, py + mesh->min_y * scale, pz - rad };
                float high[3] = { px + rad, py + mesh->max_y * scale, pz + rad };
                if (!frustum_may_see(&frustum, low, high)) {
                    continue;
                }
                if (raw_count + scene->struck_count >= PLANTS_MAX_INSTANCES) {
                    continue;
                }
                float yaw = (float)(p->look >> 6u) * (two_pi / 1024.0f);
                PlantInstanceGpu instance = {
                    .place = { px, py, pz, yaw },
                    .style = { scale, (float)p->rise[0] / (float)MORK_PLANT_RISE,
                               (float)p->rise[1] / (float)MORK_PLANT_RISE, struck ? (float)p->damage_stage : 0.0f },
                };
                if (!scene->leave_out_glow) {
                    for (int g = 0; g < MORK_PLANT_GLOWS; g++) {
                        const MorkPlantGlow *glow = &p->glows[g];
                        memcpy(instance.glows[g], glow->at, sizeof glow->at);
                        instance.glows[g][3] = (int16_t)(glow->peak + 16 * glow->apex);
                    }
                }
                bool tree = p->tree != 0u;
                PlantMeshRange parts[2] = { mesh->mesh };
                if (struck) {
                    PlantStruck drawn = {
                        .rest = meshes->rests[p->shape],
                        .wound = meshes->wounds[p->shape][p->damage_stage - 1u][p->damage_side],
                        .tree = tree,
                    };
                    struck_at[scene->struck_count] = instance;
                    scene->struck[scene->struck_count++] = drawn;
                    if (tree) {
                        parts[0] = drawn.rest;
                        parts[1] = drawn.wound;
                    }
                }
                const PlantPlace *shown = &scene->shown_aim;
                bool shown_aim = scene->has_shown_aim && shown->cx == cx && shown->cz == cz && shown->cell == p->cell;
                if (p->highlighted != 0u || shown_aim) {
                    scene->aimed = (PlantAimed){ .at = instance, .parts = { parts[0], parts[1] } };
                }
                if (struck && tree) {
                    continue;
                }
                scene->store->raw[raw_count] = instance;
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
            triangles += (uint64_t)bucket_counts[b] * (uint64_t)(meshes->entries[b].mesh.count / 3u);
        }
    }
    for (uint32_t k = 0; k < raw_count; k++) {
        uint8_t b = scene->store->raw_bucket[k];
        scene->store->sorted[cursor[b]++] = scene->store->raw[k];
    }

    /* A broken tree is two draws of its own; a rock's cracks are one over what its bucket draws. */
    uint32_t drawn = raw_count;
    for (uint32_t i = 0; i < scene->struck_count; i++) {
        const PlantStruck *struck = &scene->struck[i];
        scene->store->sorted[raw_count + i] = struck_at[i];
        drawn += struck->tree ? 1u : 0u;
        draws += struck->tree ? 2u : 1u;
        triangles += (uint64_t)((struck->rest.count + struck->wound.count) / 3u);
    }
    scene->struck_first = raw_count;

    scene->frame_instances = drawn;
    scene->frame_draws = draws;
    scene->frame_triangles = triangles;
    scene->frames++;
    scene->total_instances += drawn;
    scene->total_triangles += triangles;
    scene->total_draws += draws;
    if (drawn > scene->peak_instances) {
        scene->peak_instances = drawn;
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
