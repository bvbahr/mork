#ifndef MORK_CLIENT_TERRAIN_CULL_H
#define MORK_CLIENT_TERRAIN_CULL_H

#include <stdint.h>

#include "camera.h"
#include "mork_core.h"

/* The terrain's cull: the client's copy of the live pages by sector and of every page's header, as
   last taken from the core, and the runs of them a camera may see, nearest first. Plain
   arithmetic with no GPU, which the renderer (terrain.h) hands to the GPU and the unit tests
   (terrain_cull_test.c) check against a cull that tests every live page. The copy is kept so the
   terrain last taken is still culled for a moving camera once the session has ended. */

/* The runs of a page, and the ints of its header: its chunk's position, and its quad count with its
   runs' facings above it, a run's facings in the bits of this mask, and above those whether it is a
   page of buildings' trim (MORK_PAGE_TRIM) or of ladders' faces (MORK_PAGE_LADDERS). */
enum {
    TERRAIN_PAGE_RUNS = MORK_PAGE_QUADS / MORK_RUN_QUADS,
    TERRAIN_HEADER_INTS = 4,
    TERRAIN_FACINGS_MASK = (1 << MORK_FACES) - 1,
    /* A listed run of a chunk with cracks holds the chunk's grid (MorkCrackGrids) from this bit up,
       above the run's own number. */
    TERRAIN_GRID_SHIFT = 20,
};

static_assert((uint64_t)MORK_MAX_MESH_PAGES * TERRAIN_PAGE_RUNS <= (uint64_t)1 << TERRAIN_GRID_SHIFT,
              "a run's number lies below its grid's");
static_assert(MORK_CRACK_GRIDS <= 1 << (32 - TERRAIN_GRID_SHIFT), "a grid's number fits above it");

/* How many rings of chunks around the camera's own culling orders the pages by: ring n holds the
   chunks n chunks from the camera's along the axis they are farthest along. They reach as far as
   the fog can end, the world's height at most, past which every face is fogged and its order hides
   nothing worth shading; pages farther still, which the frustum's corners and the held ring can
   reach, share the last ring and lose only their order among themselves. */
enum { TERRAIN_RINGS = MORK_WORLD_HEIGHT_METRES / MORK_CHUNK_EDGE_METRES + 1 };

/* How far trim may reach out of the chunk that draws it: 4 voxels (core/src/world/mesh/trim.rs). */
constexpr float TERRAIN_TRIM_METRES = 2.0f;

/* A page the camera may see: its ring, the facings of the faces in its chunk, or of the trim that
   may lie round it, that may point at the camera, and its chunk's grid of cracks, 0 for none. */
typedef struct TerrainSeenPage {
    uint32_t page;
    uint32_t ring;
    uint32_t facing;
    uint32_t grid;
} TerrainSeenPage;

typedef struct TerrainCull {
    /* The session's pages, and the most sectors it holds: its chunks held. */
    uint32_t page_count;
    uint32_t sector_capacity;
    /* Every page's header, and the live pages by sector (MorkTerrain), as last taken. */
    int32_t *page_headers;
    uint32_t *next_live;
    MorkTerrainSector *sectors;
    uint32_t sector_count;
    uint32_t live_count;
    /* The pages the camera may see, as last culled, in the order they were examined, and their
       places in that list in order of ring, nearest first. */
    TerrainSeenPage *seen_pages;
    uint32_t *seen_order;
    /* The chunks with cracks, in their positions' order, as last given (terrain_cull_crack). */
    MorkCrackedChunk cracked_chunks[MORK_CRACKED_CHUNKS];
    uint32_t cracked_chunk_count;
    /* The runs drawn, as last culled, each a page's number times its runs plus the run's, with its
       chunk's grid above (TERRAIN_GRID_SHIFT), and how many: those of the pages of ladders' faces
       and those of trim apart from the rest, and of trim and of the rest those of chunks with cracks
       apart, as each is drawn apart (terrain.h). */
    uint32_t *drawn_runs;
    uint32_t drawn_count;
    uint32_t *cracked_runs;
    uint32_t cracked_count;
    uint32_t *ladder_runs;
    uint32_t ladder_count;
    uint32_t *trim_runs;
    uint32_t trim_count;
    uint32_t *cracked_trim_runs;
    uint32_t cracked_trim_count;
    /* How many chunks with cracks the runs last culled are of. */
    uint32_t cracked_listed;
    /* How many live pages the last cull examined: those of the sectors it may see. */
    uint32_t examined;
} TerrainCull;

/* Room for a session of `page_count` pages and `chunks` chunks held. False, after saying why on
   stderr, when there is no memory for it. */
bool terrain_cull_init(TerrainCull *cull, uint32_t page_count, uint32_t chunks);
void terrain_cull_shutdown(TerrainCull *cull);
/* What terrain_cull_init holds for each page, and for each chunk held. */
uint32_t terrain_cull_page_bytes(void);
uint32_t terrain_cull_chunk_bytes(void);

/* Copies the headers of the pages `terrain` says changed and its live pages by sector. False,
   after saying why on stderr and copying nothing, when its counts are past what the copy was made
   for or do not add up. */
bool terrain_cull_take(TerrainCull *cull, const MorkTerrain *terrain);

/* Takes the `count` chunks with cracks, in their positions' order, at most MORK_CRACKED_CHUNKS, whose
   runs the next culls list with their grids. */
void terrain_cull_crack(TerrainCull *cull, const MorkCrackedChunk *chunks, uint32_t count);

/* The box around `eye` of the chunk `chunk`, and of the sector whose lowest chunk is `sector`, as
   the cull tests them: every chunk's box lies inside its sector's as rounded, which the tests hold
   it to. */
void terrain_chunk_box(const MorkPosition *eye, const int32_t chunk[3], float low[3], float high[3]);
void terrain_sector_box(const MorkPosition *eye, const int32_t sector[3], float low[3], float high[3]);

/* Lists in `drawn_runs`, those of chunks with cracks in `cracked_runs`, those of the pages of
   ladders' faces in `ladder_runs` and those of trim in `trim_runs`, or in `cracked_trim_runs` where
   the chunk has cracks, the runs of the live pages whose
   chunk, or for trim what lies within TERRAIN_TRIM_METRES of it, `camera` may see in a picture `aspect`
   times as wide as it is tall and that hold a face that may point at it, nearest ring of chunks first,
   each in one list. */
void terrain_cull_list(TerrainCull *cull, const Camera *camera, float aspect);

/* The runs last culled, every list: what terrain's draws cost the GPU follows them. */
uint32_t terrain_cull_runs(const TerrainCull *cull);

#endif
