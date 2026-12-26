#ifndef MORK_CLIENT_PLANTS_SCENE_H
#define MORK_CLIENT_PLANTS_SCENE_H

#include <stddef.h>
#include <stdint.h>

#include "camera.h"
#include "mork_core.h"

/* Trees and loose rocks ("plants") on faceted ground: procedural mesh table unpacking, per-column
   ring cache, frustum culling, distance hysteresis between full and far forms, per-bucket instance
   sorting, and damage/aim shading math. Calls nothing of sokol so unit-test exercises all of it
   headlessly. */

/* Near (0 = full) and far (1 = simplified) procedural forms for every plant shape. */
constexpr uint32_t PLANTS_FORMS = 2;
constexpr uint32_t PLANTS_BUCKETS = (uint32_t)MORK_PLANT_SHAPES * PLANTS_FORMS;
/* Toroidal column cache side (power of two): tied to `MORK_MAX_SLOTS` so every horizontal view
   distance (plus kept ring and plant pad) that content validation accepts fits without capping.
   Core enforces `columns_lighting(horizontal_m + ring) = (2*(ceil(h/8) + 2) + 1)^2 <= MORK_MAX_SLOTS`,
   so `PLANTS_SIDE^2 >= MORK_MAX_SLOTS` guarantees `reach <= PLANTS_SIDE/2 - 1` for every valid content. */
constexpr uint32_t PLANTS_SIDE = 256;
constexpr uint32_t PLANTS_SLOTS = PLANTS_SIDE * PLANTS_SIDE;
static_assert((PLANTS_SIDE & (PLANTS_SIDE - 1u)) == 0u, "plant cache side must be a power of two");
static_assert((uint64_t)PLANTS_SIDE * (uint64_t)PLANTS_SIDE >= (uint64_t)MORK_MAX_SLOTS,
              "plant column cache must cover every horizontal view column allowed by MORK_MAX_SLOTS");
/* Maximum visible plant instances submitted in a single frame. */
constexpr uint32_t PLANTS_MAX_INSTANCES = 16384;
/* Hysteresis thresholds (metres) between full and far forms so walking across the boundary never flickers. */
constexpr float PLANTS_FAR_BEYOND_M = 26.0f;
constexpr float PLANTS_FULL_WITHIN_M = 22.0f;

/* Little-endian binary bundle header constants (`tools/plants/gen.mjs`). */
constexpr uint32_t PLANTS_BIN_MAGIC = 0x504c4e54u;
constexpr uint32_t PLANTS_BIN_VERSION = 1u;

/* One non-indexed triangle vertex in `plants.bin` (40 bytes). */
typedef struct PlantVertex {
    float pos[3];
    float normal[3];
    float color[4];
} PlantVertex;
static_assert(sizeof(PlantVertex) == 40, "plant vertex matches gen.mjs binary layout");

/* One bucket's range and culling bounds in `plants.bin`. */
typedef struct PlantMeshEntry {
    uint32_t first;
    uint32_t count;
    float radius;
    float min_y;
    float max_y;
    float base_reach;
} PlantMeshEntry;

/* Unpacked plant mesh bundle: 32 entries (16 shapes × 2 forms) plus aligned vertices. */
typedef struct PlantMeshTable {
    PlantMeshEntry entries[PLANTS_BUCKETS];
    const PlantVertex *vertices;
    uint32_t vertex_count;
} PlantMeshTable;

/* Per-instance vertex attributes uploaded to the GPU each frame. */
typedef struct PlantInstanceGpu {
    /* Position relative to camera eye in metres (xyz), plus yaw in radians (w). */
    float place[4];
    /* Visual scale (x), linear damage darken factor (y), aim highlight [0..1] (z), unused (w). */
    float style[4];
} PlantInstanceGpu;
static_assert(sizeof(PlantInstanceGpu) == 32, "plant GPU instance is two vec4 attributes");

/* Contiguous slice of `store->sorted` drawn by one instanced draw for one (shape, form) bucket. */
typedef struct PlantBucketRange {
    uint32_t first;
    uint32_t count;
} PlantBucketRange;

/* One cached 8×8 m chunk column of standing plants. */
typedef struct PlantColumnSlot {
    int32_t cx;
    int32_t cz;
    uint8_t valid;
    uint8_t count;
    /* Bit i is 1 while cached plant i is held in far form for LOD hysteresis. */
    uint8_t far_mask;
    uint8_t pad;
    MorkPlantInstance plants[MORK_COLUMN_PLANTS];
} PlantColumnSlot;

/* Heap-allocated backing store for a faceted session; absent on non-faceted worlds so RSS stays flat. */
typedef struct PlantSceneStore {
    PlantColumnSlot cache[PLANTS_SLOTS];
    PlantInstanceGpu raw[PLANTS_MAX_INSTANCES];
    uint8_t raw_bucket[PLANTS_MAX_INSTANCES];
    PlantInstanceGpu sorted[PLANTS_MAX_INSTANCES];
} PlantSceneStore;

/* Frame state and window counters for visible plants. */
typedef struct PlantScene {
    PlantSceneStore *store;
    PlantBucketRange ranges[PLANTS_BUCKETS];
    uint32_t frame_instances;
    uint32_t frame_draws;
    uint64_t frame_triangles;
    uint32_t frame_cold_columns;
    uint64_t frames;
    uint64_t total_instances;
    uint64_t total_triangles;
    uint64_t total_draws;
    uint32_t peak_instances;
    uint64_t peak_triangles;
    uint64_t peak_draws;
} PlantScene;

/* Unpacks a little-endian `plants.bin` buffer into `out` and an aligned heap vertex array `*vertices_out`.
   False, leaving `*out` zeroed and `*vertices_out` null, on malformed bytes or allocation failure. */
bool plants_mesh_table_unpack(const unsigned char *bytes, size_t len, PlantMeshTable *out, PlantVertex **vertices_out);

/* Unpacks the embedded `plants_meshes_bin` linked from `tools/plants/gen.mjs`. */
bool plants_mesh_table_embedded(PlantMeshTable *out, PlantVertex **vertices_out);

/* Frees vertices allocated by `plants_mesh_table_unpack` / `plants_mesh_table_embedded` and zeroes `table`. */
void plants_mesh_table_free(PlantMeshTable *table, PlantVertex **vertices);

/* Linear darkening multiplier for damage stages 0..=3 (0 undamaged -> 1.0, 3 nearly felled -> 0.00003). */
float plants_darken_factor(uint8_t damage_stage);

/* Applies the exact aim-highlight then linear damage-darken tint used by the plant fragment shader. */
void plants_shade_albedo(const float albedo[static 3], float darken, float highlight, float out[static 3]);

/* Invalidates a single cached column if present without disturbing neighbours or their LOD hysteresis. */
void plants_scene_invalidate(PlantScene *scene, int32_t cx, int32_t cz);

/* Invalidates all cached columns (e.g. on content reload or rejoin) without releasing `store`. */
void plants_scene_reset(PlantScene *scene);

/* Clears window statistics (`frames`, totals, peaks) while keeping the column cache warm. */
void plants_scene_clear_stats(PlantScene *scene);

/* Releases the backing store and zeroes `scene`. */
void plants_scene_shutdown(PlantScene *scene);

/* Prepares the frame's visible, frustum-culled, bucket-sorted plant instances.
   When `faceted` is false, does nothing and leaves `frame_instances = 0` without calling `core` or
   allocating `store`. When `fetch_from_core` is true, cache misses query `mork_core_column_plants`;
   cold columns (`ready == 0`) are skipped without caching so a later frame retries them.
   Returns false only on a core error or allocation failure. */
bool plants_scene_prepare(PlantScene *scene, MorkCore *core, const PlantMeshTable *meshes, const Camera *camera,
                          float aspect, bool faceted, bool fetch_from_core);

/* Prints a one-line plant triangle/draw/instance summary if any faceted frame was prepared. */
void plants_scene_report(const PlantScene *scene);

#endif
