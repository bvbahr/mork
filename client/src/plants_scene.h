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

/* Shared wound and aim-highlight constants used verbatim by `plants_scene.c` and the plant shaders.
   Linear raw-material colours indexed by material (0 = raw split wood, 1 = broken pale stone):
   both stay >= 30/255 in at least one daylight screen channel from every bark and stone colour,
   aimed and unaimed, sunny and shaded. */
#define PLANTS_WOUND_WOOD_R 0.681
#define PLANTS_WOUND_WOOD_G 0.350
#define PLANTS_WOUND_WOOD_B 0.056
#define PLANTS_WOUND_ROCK_R 0.980
#define PLANTS_WOUND_ROCK_G 0.950
#define PLANTS_WOUND_ROCK_B 0.860
#define PLANTS_HIGHLIGHT_R 1.0
#define PLANTS_HIGHLIGHT_G 0.96
#define PLANTS_HIGHLIGHT_B 0.78
#define PLANTS_HIGHLIGHT_BLEND 0.35
/* Facet-stepped wound edge offsets in object space so cuts step cleanly along facet seams. */
#define PLANTS_TRUNK_EDGE_X 0.065
#define PLANTS_TRUNK_EDGE_Z 0.045
#define PLANTS_ROCK_EDGE_X 0.16
#define PLANTS_ROCK_EDGE_Z 0.12

/* Centre height (metres above foot) of a struck trunk's raw-wood band. */
constexpr float PLANTS_TRUNK_WOUND_MID_M = 1.10f;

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
    /* Visual scale (x), wound patch middle height in metres (y), aim highlight [0..1] (z),
       signed wound patch half-height in metres: >0 raw wood, <0 broken stone, 0 undamaged (w). */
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

/* True for wood/tree shapes (0..4, 9..11), false for rock/stone shapes (5..8, 12..15). */
bool plants_shape_is_tree(uint8_t shape);

/* Wound patch centre height in metres above the plant's foot (`full_max_y` is the full mesh's max_y). */
float plants_wound_mid(uint8_t shape, float full_max_y, float scale);

/* Signed wound patch half-height in metres for damage stages 0..=3: 0 undamaged, >0 raw wood on a
   tree trunk (0.25 / 0.60 / 1.10 m tall), <0 broken stone on a rock (1/5, 2/5, 2/3 of rock height). */
float plants_wound_signed_half(uint8_t shape, float full_max_y, float scale, uint8_t damage_stage);

/* Facet-stepped vertical offset (metres) used in both vertex shader and tests. */
float plants_wound_edge_step(const float normal[static 3], float wound_mid, float wound_signed_half);

/* Applies the exact growing wound patch and aim-highlight rule used by the plant fragment shader:
   inside the patch returns the raw material colour unchanged by aim highlight; outside keeps the
   plant's own albedo (no darkening) tinted toward warm highlight while aimed at. */
void plants_shade_albedo(const float albedo[static 3], float wound_rel, float wound_signed_half, float highlight,
                         float out[static 3]);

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
