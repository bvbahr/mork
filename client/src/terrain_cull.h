#ifndef MORK_CLIENT_TERRAIN_CULL_H
#define MORK_CLIENT_TERRAIN_CULL_H

#include <stdint.h>

#include "camera.h"
#include "look_facets.h"
#include "mork_core.h"

/* Over a run's number in the lists, that it is drawn as the mesh has it: its facets are not known. */
constexpr uint32_t TERRAIN_RUN_AS_MESHED = 1u << 31;
/* And that no light reaches it. */
constexpr uint32_t TERRAIN_RUN_DARK = 1u << 30;
/* And on one whose quads are some in the open and some in the dark. */
constexpr uint32_t TERRAIN_RUN_MIXED = 1u << 29;

/* The terrain's cull: the client's copy of the live pages by sector and of every page's header, as
   last taken from the core, and the runs of them a camera may see, nearest first. Plain
   arithmetic with no GPU, which the renderer (terrain.h) hands to the GPU and the unit tests
   (terrain_cull_test.c) check against a cull that tests every live page. The copy is kept so the
   terrain last taken is still culled for a moving camera once the session has ended. */

/* The runs of a page, and the ints of its header: its chunk's position, and its quad count with its
   runs' facings above it, a run's facings in the bits of this mask, and above those whether it is a
   page of ladders' faces (MORK_PAGE_LADDERS). */
enum {
    TERRAIN_PAGE_RUNS = MORK_PAGE_QUADS / MORK_RUN_QUADS,
    TERRAIN_HEADER_INTS = 4,
    TERRAIN_FACINGS_MASK = (1 << MORK_FACES) - 1,
};

/* How many rings of chunks around the camera's own culling orders the pages by: ring n holds the
   chunks n chunks from the camera's along the axis they are farthest along. They reach as far as
   the fog can end, the world's height at most, past which every face is fogged and its order hides
   nothing worth shading; pages farther still, which the frustum's corners and the held ring can
   reach, share the last ring and lose only their order among themselves. */
enum { TERRAIN_RINGS = MORK_WORLD_HEIGHT_METRES / MORK_CHUNK_EDGE_METRES + 1 };

/* The rings by the eye whose facets are drawn from the front alone (terrain.h): 16 m at the least. */
#define TERRAIN_NEAR_RINGS 3

/* A page the camera may see: its ring, and the facings of the faces in its chunk that may point at
   the camera. */
typedef struct TerrainSeenPage {
    uint32_t page;
    uint32_t ring;
    uint32_t facing;
} TerrainSeenPage;

/* What may light or shade the ground besides the open sky, from the eye in metres: places with how far each
   reaches, and bodies whose shadows fall along `away`. */
enum { TERRAIN_BODIES = 16 };
typedef struct TerrainStirs {
    /* Any place may be lit. */
    bool everywhere;
    uint32_t light_count;
    float lights[MORK_LIGHT_SLOTS][4];
    uint32_t body_count;
    float bodies[TERRAIN_BODIES][3];
    float away[3];
} TerrainStirs;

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
    /* The runs drawn, as last culled, each a page's number times its runs plus the run's, and how
       many: those of the pages of ladders' faces apart from the rest, as they are drawn apart
       (terrain.h). */
    uint32_t *drawn_runs;
    uint32_t drawn_count;
    uint32_t *ladder_runs;
    uint32_t ladder_count;
    /* Under `facets`, the runs of natural ground alone, apart from the rest. */
    uint32_t *natural_runs;
    uint32_t natural_count;
    /* And of those, the runs that one light lies on all of: the open sky's, then none, `dark_count` of them. */
    uint32_t *even_runs;
    uint32_t even_count;
    uint32_t *dark_runs;
    uint32_t dark_count;
    /* How many of the natural runs and of the open sky's lie in the rings by the eye: they are listed first. */
    uint32_t natural_near, even_near;
    TerrainStirs stirs;
    /* What each run draws, where the look study's facets draw faces off their own planes and out of their
       chunks, or null: runs are then left out by this in place of the voxels' facings. */
    const FacetRuns *facets;
    /* How many live pages the last cull examined: those of the sectors it may see. */
    uint32_t examined;
} TerrainCull;

/* Room for a session of `page_count` pages and `chunks` chunks held. False, after saying why on
   stderr, when there is no memory for it. */
bool terrain_cull_init(TerrainCull *cull, uint32_t page_count, uint32_t chunks);
void terrain_cull_shutdown(TerrainCull *cull);

/* Copies the headers of the pages `terrain` says changed and its live pages by sector. False,
   after saying why on stderr and copying nothing, when its counts are past what the copy was made
   for or do not add up. */
bool terrain_cull_take(TerrainCull *cull, const MorkTerrain *terrain);

/* The box around `eye` of the chunk `chunk`, and of the sector whose lowest chunk is `sector`, as
   the cull tests them: every chunk's box lies inside its sector's as rounded, which the tests hold
   it to. */
void terrain_chunk_box(const MorkPosition *eye, const int32_t chunk[3], float low[3], float high[3]);
void terrain_sector_box(const MorkPosition *eye, const int32_t sector[3], float low[3], float high[3]);

/* Lists in `drawn_runs`, and those of the pages of ladders' faces in `ladder_runs`, the runs of the
   live pages whose chunk `camera` may see in a picture `aspect` times as wide as it is tall and that
   hold a face that may point at it, nearest ring of chunks first. */
void terrain_cull_list(TerrainCull *cull, const Camera *camera, float aspect);

/* The runs last culled, every list: what terrain's draws cost the GPU follows them. */
uint32_t terrain_cull_runs(const TerrainCull *cull);

#endif
