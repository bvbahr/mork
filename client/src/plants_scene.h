#ifndef MORK_CLIENT_PLANTS_SCENE_H
#define MORK_CLIENT_PLANTS_SCENE_H

#include <stddef.h>
#include <stdint.h>

#include "camera.h"
#include "mork_core.h"

/* Trees and loose rocks ("plants") on faceted ground: procedural mesh table unpacking, per-column
   ring cache, frustum culling, distance hysteresis between full and far forms, per-bucket instance
   sorting, and which parts a struck or aimed-at plant is drawn from. Calls nothing of sokol so unit-test exercises all of it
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

/* The most struck plants drawn as struck in a frame, the core's table of what is damaged being as long; one past
   them would be drawn unhurt. */
constexpr uint32_t PLANTS_MAX_STRUCK = MORK_CRACKS_SHOWN;

/* Little-endian binary bundle header constants (`tools/plants/gen.mjs`). */
constexpr uint32_t PLANTS_BIN_MAGIC = 0x504c4e54u;
constexpr uint32_t PLANTS_BIN_VERSION = 2u;

/* A corner of a plant's mesh in `plants.bin`. A crack's has its middle line's place, its face's normal, and in
   `color`, signed, which way and how far from the line it lies: the way in the first three, and in the last the
   share of its stage's half width. */
typedef struct PlantVertex {
    float pos[3];
    /* Signed, 127 for 1. */
    int8_t normal[4];
    /* Linear, 65535 for 1. The last is 0 for what lies on the ground about the foot, which follows its slope. */
    uint16_t color[4];
} PlantVertex;
static_assert(sizeof(PlantVertex) == 24, "plant vertex matches gen.mjs binary layout");

/* What of the indices a mesh, or a part of one, is. */
typedef struct PlantMeshRange {
    uint32_t first;
    uint32_t count;
} PlantMeshRange;

/* One bucket's indices and culling bounds in `plants.bin`. */
typedef struct PlantMeshEntry {
    PlantMeshRange mesh;
    float radius;
    float min_y;
    float max_y;
    float base_reach;
} PlantMeshEntry;

/* The bundle, read in place: the whole plants (16 shapes × 2 forms), and of each shape struck, by stage and side,
   what is drawn in the place of a tree, or over a rock as its cracks. */
typedef struct PlantMeshTable {
    PlantMeshEntry entries[PLANTS_BUCKETS];
    /* What no blow touches of a tree; empty of a rock. */
    PlantMeshRange rests[MORK_PLANT_SHAPES];
    /* A tree's broken part, or a rock's cracks. */
    PlantMeshRange wounds[MORK_PLANT_SHAPES][MORK_CRACK_STAGES][MORK_PLANT_SIDES];
    /* `vertex_count` of PlantVertex and `index_count` of uint32_t, as bytes: nothing aligns them. */
    const unsigned char *vertices;
    const unsigned char *indices;
    uint32_t vertex_count;
    uint32_t index_count;
} PlantMeshTable;

/* Per-instance vertex attributes uploaded to the GPU each frame. */
typedef struct PlantInstanceGpu {
    /* Position relative to camera eye in metres (xyz), plus yaw in radians (w). */
    float place[4];
    /* Visual scale (x), how the ground at its foot rises along x (y) and z (z), told of a struck one only, and the
       stage of its damage (w). */
    float style[4];
    /* The light of the world's blocks over it, the brightest of these: how far from its foot the voxel lies that one
       falls from, in MORK_PLANT_Qths of a voxel (xyz), and its most, with sixteen times what it falls from above it
       (w). */
    int16_t glows[MORK_PLANT_GLOWS][4];
} PlantInstanceGpu;
static_assert(sizeof(PlantInstanceGpu) == 48, "plant GPU instance is two vec4 and two short4 attributes");

/* Contiguous slice of `store->sorted` drawn by one instanced draw for one (shape, form) bucket. */
typedef struct PlantBucketRange {
    uint32_t first;
    uint32_t count;
} PlantBucketRange;

/* A struck plant to draw, its instance the frame's `struck_first` and its place here on. */
typedef struct PlantStruck {
    /* What of it no blow touches, empty for a rock, which its bucket draws whole. */
    PlantMeshRange rest;
    /* A tree's broken part, or the cracks over a rock. */
    PlantMeshRange wound;
    bool tree;
} PlantStruck;

/* The plant aimed at, for the line about it: the parts it is drawn from, none when nothing is aimed at. */
typedef struct PlantAimed {
    PlantInstanceGpu at;
    PlantMeshRange parts[2];
} PlantAimed;

/* A plant by its place: a chunk column and a cell in it. */
typedef struct PlantPlace {
    int32_t cx;
    int32_t cz;
    uint8_t cell;
} PlantPlace;

/* One cached 8×8 m chunk column of standing plants. */
typedef struct PlantColumnSlot {
    int32_t cx;
    int32_t cz;
    uint8_t valid;
    uint8_t count;
    /* Bit `cell` is 1 while the plant of that cell is held in far form for LOD hysteresis, also while the column is
       fetched again: the forms of those beside a struck or felled one stay as they are. */
    uint8_t far_mask;
    uint8_t pad;
    MorkPlantInstance plants[MORK_COLUMN_PLANTS];
} PlantColumnSlot;

/* A faceted session's columns and instances, on the heap (plants_scene_open); absent on non-faceted worlds so RSS
   stays flat. */
typedef struct PlantSceneStore {
    PlantColumnSlot cache[PLANTS_SLOTS];
    PlantInstanceGpu raw[PLANTS_MAX_INSTANCES];
    uint8_t raw_bucket[PLANTS_MAX_INSTANCES];
    /* The buckets' instances, then the struck ones'. */
    PlantInstanceGpu sorted[PLANTS_MAX_INSTANCES + PLANTS_MAX_STRUCK];
} PlantSceneStore;

/* Frame state and window counters for visible plants. */
typedef struct PlantScene {
    PlantSceneStore *store;
    PlantBucketRange ranges[PLANTS_BUCKETS];
    PlantStruck struck[PLANTS_MAX_STRUCK];
    uint32_t struck_count;
    /* Where the struck ones' instances start in `sorted`, which is how many the buckets have. */
    uint32_t struck_first;
    PlantAimed aimed;
    /* A run's own plant to draw as aimed at (--aimed-plant), whatever the player aims at. */
    bool has_shown_aim;
    PlantPlace shown_aim;
    /* A check run leaves the light of the world's blocks off the plants, to see the check fail
       (--check-darken plants-lamp). */
    bool leave_out_glow;
    /* The plants drawn. */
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

/* Reads the bundle of `len` bytes into `out`, which points into it from then on. False, after saying why on stderr
   and leaving `*out` zeroed, when it is not what gen.mjs writes for this client. */
bool plants_mesh_table_read(const unsigned char *bytes, size_t len, PlantMeshTable *out);

/* Reads the embedded `plants_meshes_bin` made by `tools/plants/gen.mjs`. */
bool plants_mesh_table_embedded(PlantMeshTable *out);

/* Allocates the scene's store, if it has none yet, for the frames to find it there. False, after saying why on stderr,
   when there is no memory for it. */
bool plants_scene_open(PlantScene *scene);

/* Has a single cached column fetched again, if present, without disturbing its or its neighbours' LOD hysteresis. */
void plants_scene_invalidate(PlantScene *scene, int32_t cx, int32_t cz);

/* Invalidates all cached columns (e.g. on content reload or rejoin) without releasing `store`. */
void plants_scene_reset(PlantScene *scene);

/* Clears window statistics (`frames`, totals, peaks) while keeping the column cache warm. */
void plants_scene_clear_stats(PlantScene *scene);

/* Releases the backing store and zeroes `scene`. */
void plants_scene_shutdown(PlantScene *scene);

/* Prepares the frame's visible, frustum-culled, bucket-sorted plant instances.
   When `faceted` is false, does nothing and leaves `frame_instances = 0` without calling `core`; else the scene is
   open (plants_scene_open), as preparing allocates nothing. When `fetch_from_core` is true, cache misses query `mork_core_column_plants`;
   cold columns (`ready == 0`) are skipped without caching so a later frame retries them.
   Returns false, after saying why on stderr, on a core error and for a scene that is not open. */
bool plants_scene_prepare(PlantScene *scene, MorkCore *core, const PlantMeshTable *meshes, const Camera *camera,
                          float aspect, bool faceted, bool fetch_from_core);

/* Prints a one-line plant triangle/draw/instance summary if any faceted frame was prepared. */
void plants_scene_report(const PlantScene *scene);

#endif
