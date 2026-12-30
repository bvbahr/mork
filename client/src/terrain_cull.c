#include "terrain_cull.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

constexpr float CHUNK_METRES = (float)MORK_CHUNK_EDGE_METRES;

bool terrain_cull_init(TerrainCull *cull, uint32_t page_count, uint32_t chunks)
{
    memset(cull, 0, sizeof *cull);
    cull->page_count = page_count;
    cull->sector_capacity = chunks;
    cull->page_headers = malloc((size_t)page_count * TERRAIN_HEADER_INTS * sizeof *cull->page_headers);
    cull->next_live = malloc((size_t)page_count * sizeof *cull->next_live);
    cull->sectors = malloc((size_t)chunks * sizeof *cull->sectors);
    cull->seen_pages = malloc((size_t)page_count * sizeof *cull->seen_pages);
    cull->seen_order = malloc((size_t)page_count * sizeof *cull->seen_order);
    cull->drawn_runs = malloc((size_t)page_count * TERRAIN_PAGE_RUNS * sizeof *cull->drawn_runs);
    cull->cracked_runs = malloc((size_t)page_count * TERRAIN_PAGE_RUNS * sizeof *cull->cracked_runs);
    cull->ladder_runs = malloc((size_t)page_count * TERRAIN_PAGE_RUNS * sizeof *cull->ladder_runs);
    cull->trim_runs = malloc((size_t)page_count * TERRAIN_PAGE_RUNS * sizeof *cull->trim_runs);
    cull->cracked_trim_runs = malloc((size_t)page_count * TERRAIN_PAGE_RUNS * sizeof *cull->cracked_trim_runs);
    if (cull->page_headers == nullptr || cull->next_live == nullptr || cull->sectors == nullptr
        || cull->seen_pages == nullptr || cull->seen_order == nullptr || cull->drawn_runs == nullptr
        || cull->cracked_runs == nullptr || cull->ladder_runs == nullptr || cull->trim_runs == nullptr
        || cull->cracked_trim_runs == nullptr) {
        fprintf(stderr, "terrain: no memory for the cull's copy of %u pages in %u sectors\n", (unsigned)page_count,
                (unsigned)chunks);
        return false;
    }
    return true;
}

uint32_t terrain_cull_page_bytes(void)
{
    const TerrainCull *cull = nullptr;
    return (uint32_t)(TERRAIN_HEADER_INTS * sizeof *cull->page_headers + sizeof *cull->next_live
                      + sizeof *cull->seen_pages + sizeof *cull->seen_order
                      + TERRAIN_PAGE_RUNS
                            * (sizeof *cull->drawn_runs + sizeof *cull->cracked_runs + sizeof *cull->ladder_runs
                               + sizeof *cull->trim_runs + sizeof *cull->cracked_trim_runs));
}

uint32_t terrain_cull_chunk_bytes(void)
{
    const TerrainCull *cull = nullptr;
    return (uint32_t)sizeof *cull->sectors;
}

void terrain_cull_shutdown(TerrainCull *cull)
{
    free(cull->page_headers);
    free(cull->next_live);
    free(cull->sectors);
    free(cull->seen_pages);
    free(cull->seen_order);
    free(cull->drawn_runs);
    free(cull->cracked_runs);
    free(cull->ladder_runs);
    free(cull->trim_runs);
    free(cull->cracked_trim_runs);
    memset(cull, 0, sizeof *cull);
}

bool terrain_cull_take(TerrainCull *cull, const MorkTerrain *terrain)
{
    /* The lists name each page at most once, and a sector is held only while a chunk of it is;
       more would overrun what was sized for them. */
    if (terrain->page_count != cull->page_count || terrain->dirty_count > cull->page_count
        || terrain->live_count > cull->page_count || terrain->sector_count > cull->sector_capacity) {
        fprintf(stderr,
                "terrain: the core lists %u changed and %u live pages of %u in %u sectors, past the %u pages and %u "
                "sectors made room for\n",
                (unsigned)terrain->dirty_count, (unsigned)terrain->live_count, (unsigned)terrain->page_count,
                (unsigned)terrain->sector_count, (unsigned)cull->page_count, (unsigned)cull->sector_capacity);
        return false;
    }
    uint64_t pages = 0;
    for (uint32_t at = 0; at < terrain->sector_count; at++) {
        pages += terrain->sectors[at].pages;
    }
    if (pages != terrain->live_count) {
        fprintf(stderr, "terrain: the core's sectors hold %llu pages, not its %u live ones\n", (unsigned long long)pages,
                (unsigned)terrain->live_count);
        return false;
    }
    /* The renderer copies the changed pages' quads by these numbers too (terrain_upload). */
    for (uint32_t at = 0; at < terrain->dirty_count; at++) {
        if (terrain->dirty[at] >= cull->page_count) {
            fprintf(stderr, "terrain: the core lists page %u changed, past its %u\n", (unsigned)terrain->dirty[at],
                    (unsigned)cull->page_count);
            return false;
        }
    }
    for (uint32_t at = 0; at < terrain->dirty_count; at++) {
        size_t header = (size_t)terrain->dirty[at] * TERRAIN_HEADER_INTS;
        memcpy(&cull->page_headers[header], &terrain->page_headers[header], TERRAIN_HEADER_INTS * sizeof(int32_t));
    }
    memcpy(cull->next_live, terrain->next_live, (size_t)cull->page_count * sizeof *cull->next_live);
    if (terrain->sector_count > 0) {
        memcpy(cull->sectors, terrain->sectors, (size_t)terrain->sector_count * sizeof *cull->sectors);
    }
    cull->sector_count = terrain->sector_count;
    cull->live_count = terrain->live_count;
    return true;
}

/* Where the chunk `chunks` chunks along an axis from the eye's begins, from an eye `offset` metres
   into its own. The edge is a power of two, so the product is exact and the one rounding is the
   subtraction's, fused or not: every box the cull tests has its corners from this one rounding.
   The chunks are counted in 64 bits, as a broken view's positions may lie anywhere. */
static float chunk_start(int64_t chunks, float offset)
{
    return (float)chunks * CHUNK_METRES - offset;
}

void terrain_chunk_box(const MorkPosition *eye, const int32_t chunk[3], float low[3], float high[3])
{
    for (int axis = 0; axis < 3; axis++) {
        low[axis] = chunk_start((int64_t)chunk[axis] - eye->chunk[axis], eye->offset[axis]);
        high[axis] = low[axis] + CHUNK_METRES;
    }
}

/* The high corner is the last chunk's, as its box has it, never the low corner plus the sector's
   edge, which rounds at another magnitude and can fall short of the last chunk's. */
void terrain_sector_box(const MorkPosition *eye, const int32_t sector[3], float low[3], float high[3])
{
    for (int axis = 0; axis < 3; axis++) {
        int64_t first = (int64_t)sector[axis] - eye->chunk[axis];
        low[axis] = chunk_start(first, eye->offset[axis]);
        high[axis] = chunk_start(first + MORK_SECTOR_CHUNKS - 1, eye->offset[axis]) + CHUNK_METRES;
    }
}

/* The facings, as bits by face, of the faces in a box from `low` to `high` around the eye that may
   point at it: a face is seen only from in front of it, and the box holds every face's plane. */
static uint32_t facing_eye(const float low[3], const float high[3])
{
    uint32_t facings = 0;
    for (int axis = 0; axis < 3; axis++) {
        facings |= (high[axis] >= 0 ? 1u : 0u) << (2 * axis);
        facings |= (low[axis] <= 0 ? 1u : 0u) << (2 * axis + 1);
    }
    return facings;
}

/* Moves a box's corners out by what trim may reach past its chunk. The subtraction and the addition
   are monotone, so a widened chunk's box lies inside its sector's widened. */
static void widen(float low[3], float high[3])
{
    for (int axis = 0; axis < 3; axis++) {
        low[axis] -= TERRAIN_TRIM_METRES;
        high[axis] += TERRAIN_TRIM_METRES;
    }
}

void terrain_cull_crack(TerrainCull *cull, const MorkCrackedChunk *chunks, uint32_t count)
{
    cull->cracked_chunk_count = count <= MORK_CRACKED_CHUNKS ? count : MORK_CRACKED_CHUNKS;
    memcpy(cull->cracked_chunks, chunks, (size_t)cull->cracked_chunk_count * sizeof *chunks);
}

/* The grid of cracks of the chunk `chunk`, 0 for none, by halving the chunks in their order. */
static uint32_t grid_of(const TerrainCull *cull, const int32_t chunk[3])
{
    uint32_t low = 0, high = cull->cracked_chunk_count;
    while (low < high) {
        uint32_t middle = (low + high) / 2;
        const MorkCrackedChunk *cracked = &cull->cracked_chunks[middle];
        int order = 0;
        for (int axis = 0; axis < 3 && order == 0; axis++) {
            order = (cracked->chunk[axis] > chunk[axis]) - (cracked->chunk[axis] < chunk[axis]);
        }
        if (order == 0) {
            return cracked->grid;
        }
        if (order < 0) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    return 0;
}

/* Lists the runs of the seen pages that hold a face that may point at the camera, nearest ring
   first, so that the depth test hides a face behind a nearer one before its fragments are shaded,
   those of the pages of ladders' faces and of trim apart, and those of chunks with cracks, trim's apart
   from the rest. A count of each ring orders them in two passes, which a comparison sort of thousands of pages each frame would not. */
static void list_runs(TerrainCull *cull, uint32_t seen, uint32_t starts[TERRAIN_RINGS + 1])
{
    for (uint32_t ring = 0; ring < TERRAIN_RINGS; ring++) {
        starts[ring + 1] += starts[ring];
    }
    for (uint32_t at = 0; at < seen; at++) {
        cull->seen_order[starts[cull->seen_pages[at].ring]++] = at;
    }
    cull->drawn_count = 0;
    cull->cracked_count = 0;
    cull->ladder_count = 0;
    cull->trim_count = 0;
    cull->cracked_trim_count = 0;
    /* The grids, by number, that some run listed is of. */
    uint64_t grids[(MORK_CRACK_GRIDS + 63) / 64] = { 0 };
    for (uint32_t at = 0; at < seen; at++) {
        const TerrainSeenPage *seen_page = &cull->seen_pages[cull->seen_order[at]];
        uint32_t page = seen_page->page, facing = seen_page->facing;
        uint32_t word = (uint32_t)cull->page_headers[(size_t)page * TERRAIN_HEADER_INTS + 3];
        bool ladders = (word & MORK_PAGE_LADDERS) != 0, trim = (word & MORK_PAGE_TRIM) != 0;
        uint32_t grid = seen_page->grid;
        uint32_t *runs = ladders             ? cull->ladder_runs
                         : trim && grid != 0 ? cull->cracked_trim_runs
                         : trim              ? cull->trim_runs
                         : grid != 0         ? cull->cracked_runs
                                             : cull->drawn_runs;
        uint32_t *count = ladders             ? &cull->ladder_count
                          : trim && grid != 0 ? &cull->cracked_trim_count
                          : trim              ? &cull->trim_count
                          : grid != 0         ? &cull->cracked_count
                                              : &cull->drawn_count;
        uint32_t facings = word >> MORK_PAGE_COUNT_BITS;
        for (uint32_t run = 0; run < TERRAIN_PAGE_RUNS; run++) {
            if ((facings >> (run * MORK_FACES) & TERRAIN_FACINGS_MASK & facing) != 0) {
                runs[(*count)++] = (page * TERRAIN_PAGE_RUNS + run) | grid << TERRAIN_GRID_SHIFT;
                grids[grid / 64] |= (uint64_t)1 << grid % 64;
            }
        }
    }
    grids[0] &= ~(uint64_t)1;
    cull->cracked_listed = 0;
    for (size_t at = 0; at < sizeof grids / sizeof *grids; at++) {
        cull->cracked_listed += (uint32_t)__builtin_popcountll(grids[at]);
    }
}

/* The live pages are grouped by sector so that the cull's work follows what the camera may see,
   not every live page: one test rejects a sector's pages, and only those of the sectors the
   frustum may see are examined, each chunk's box tested once for its pages, which sit side by
   side. Walking every live page cost the frame most of its terrain step at a wide view
   (L-HG74MGKXZUORH7OS).

   A sector rejected must hold no page the page's own test would see, or terrain would go missing.
   The test of a box is monotone in its corners, so it is enough that every page's box lies inside
   its sector's as rounded: the sector's low corner is its lowest chunk's, and its high corner its
   last chunk's, each by `chunk_start` as a page's is (terrain_sector_box). Both boxes go through
   the one `frustum_may_see`, compiled apart in camera_view.c, so the two tests round alike; were it
   inlined into both, each call could contract its arithmetic differently. The core's word that each page's chunk
   lies in its sector (MorkTerrain) is what makes this hold; the walk is bounded by the counts
   whatever the chains hold, so a core that broke it could list wrong runs but never write past the
   lists.

   Trim reaches out of its chunk, so the box of a sector that holds any is tested widened, and its
   chunks' twice: as they are for their blocks, and widened for their trim. */
void terrain_cull_list(TerrainCull *cull, const Camera *camera, float aspect)
{
    Frustum frustum;
    camera_frustum(camera, aspect, &frustum);
    const MorkPosition *eye = &camera->eye;
    /* How many pages lie in the rings nearer than each, then where the next of each ring goes. */
    uint32_t starts[TERRAIN_RINGS + 1] = { 0 };
    uint32_t seen = 0, examined = 0;
    for (uint32_t at = 0; at < cull->sector_count; at++) {
        const MorkTerrainSector *sector = &cull->sectors[at];
        float low[3], high[3];
        terrain_sector_box(eye, sector->low, low, high);
        bool has_trim = sector->trim_pages > 0;
        if (has_trim) {
            widen(low, high);
        }
        if (!frustum_may_see(&frustum, low, high)) {
            continue;
        }
        /* The chunk tested last, and what its test found: its ring, whether it may be seen, and
           the facings that may point at the eye; and the last two for its trim. */
        const int32_t *chunk = nullptr;
        uint32_t ring = 0, facing = 0, trim_facing = 0, grid = 0;
        bool chunk_seen = false, trim_seen = false;
        uint32_t left = cull->live_count - examined;
        left = sector->pages < left ? sector->pages : left;
        for (uint32_t page = sector->first; left > 0 && page < cull->page_count; left--) {
            examined++;
            const int32_t *header = &cull->page_headers[(size_t)page * TERRAIN_HEADER_INTS];
            if (chunk == nullptr || memcmp(header, chunk, 3 * sizeof *header) != 0) {
                chunk = header;
                terrain_chunk_box(eye, header, low, high);
                chunk_seen = frustum_may_see(&frustum, low, high);
                uint64_t farthest = 0;
                for (int axis = 0; axis < 3; axis++) {
                    int64_t chunks = (int64_t)header[axis] - eye->chunk[axis];
                    uint64_t across = (uint64_t)(chunks < 0 ? -chunks : chunks);
                    farthest = across > farthest ? across : farthest;
                }
                /* The last ring catches every page past it (TERRAIN_RINGS). */
                ring = farthest < TERRAIN_RINGS ? (uint32_t)farthest : TERRAIN_RINGS - 1;
                facing = facing_eye(low, high);
                if (has_trim) {
                    widen(low, high);
                    trim_seen = frustum_may_see(&frustum, low, high);
                    trim_facing = facing_eye(low, high);
                }
                bool any_seen = chunk_seen || trim_seen;
                grid = any_seen && cull->cracked_chunk_count > 0 ? grid_of(cull, header) : 0;
            }
            bool trim = ((uint32_t)header[3] & MORK_PAGE_TRIM) != 0;
            if (trim ? trim_seen : chunk_seen) {
                starts[ring + 1]++;
                cull->seen_pages[seen++] = (TerrainSeenPage){
                    .page = page, .ring = ring, .facing = trim ? trim_facing : facing, .grid = grid,
                };
            }
            page = cull->next_live[page];
        }
    }
    cull->examined = examined;
    list_runs(cull, seen, starts);
}

uint32_t terrain_cull_runs(const TerrainCull *cull)
{
    return cull->drawn_count + cull->cracked_count + cull->ladder_count + cull->trim_count
           + cull->cracked_trim_count;
}
