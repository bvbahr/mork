#include "terrain_cull.h"

#include <math.h>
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
    cull->ladder_runs = malloc((size_t)page_count * TERRAIN_PAGE_RUNS * sizeof *cull->ladder_runs);
    cull->natural_runs = malloc((size_t)page_count * TERRAIN_PAGE_RUNS * sizeof *cull->natural_runs);
    cull->even_runs = malloc((size_t)page_count * TERRAIN_PAGE_RUNS * sizeof *cull->even_runs);
    cull->dark_runs = malloc((size_t)page_count * TERRAIN_PAGE_RUNS * sizeof *cull->dark_runs);
    cull->stirs.everywhere = true;
    if (cull->page_headers == nullptr || cull->next_live == nullptr || cull->sectors == nullptr
        || cull->seen_pages == nullptr || cull->seen_order == nullptr || cull->drawn_runs == nullptr
        || cull->ladder_runs == nullptr || cull->natural_runs == nullptr || cull->even_runs == nullptr
        || cull->dark_runs == nullptr) {
        fprintf(stderr, "terrain: no memory for the cull's copy of %u pages in %u sectors\n", (unsigned)page_count,
                (unsigned)chunks);
        return false;
    }
    return true;
}

void terrain_cull_shutdown(TerrainCull *cull)
{
    free(cull->page_headers);
    free(cull->next_live);
    free(cull->sectors);
    free(cull->seen_pages);
    free(cull->seen_order);
    free(cull->drawn_runs);
    free(cull->ladder_runs);
    free(cull->natural_runs);
    free(cull->even_runs);
    free(cull->dark_runs);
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

/* Whether a facet of `run` may be seen from `eye`, from the chunk's low corner in metres: as far as the eye lies
   along what any of them faces, past the least of their planes. */
static bool run_may_see(const FacetRun *run, const float eye[3])
{
    float along = run->axis[0] * eye[0] + run->axis[1] * eye[1] + run->axis[2] * eye[2];
    float squared = eye[0] * eye[0] + eye[1] * eye[1] + eye[2] * eye[2];
    float length = sqrtf(squared);
    float reach = along >= length * run->leans_cos
                    ? length : along * run->leans_cos + sqrtf(fmaxf(squared - along * along, 0)) * run->leans_sin;
    /* A little more, for what the sums above lose to rounding: the corners are those that are drawn. */
    return reach + 0.0005f * length + 0.01f > run->depth;
}

/* Whether a light or a shadow of `stirs` may fall in the box from `low` to `high`. They are those of the frame
   before, so each reaches a little farther. */
static bool stirred(const TerrainStirs *stirs, const float low[3], const float high[3])
{
    constexpr float MORE = 2;
    for (uint32_t i = 0; i < stirs->light_count; i++) {
        const float *light = stirs->lights[i];
        float squared = 0;
        for (int axis = 0; axis < 3; axis++) {
            float off = fmaxf(fmaxf(low[axis] - light[axis], light[axis] - high[axis]), 0);
            squared += off * off;
        }
        if (squared <= (light[3] + MORE) * (light[3] + MORE)) {
            return true;
        }
    }
    for (uint32_t i = 0; i < stirs->body_count; i++) {
        /* The stretch of the shadow's way inside the box, metres along it. */
        float from = -MORE, to = 1e6f;
        for (int axis = 0; axis < 3; axis++) {
            float way = stirs->away[axis], at = stirs->bodies[i][axis];
            float one = low[axis] - MORE - at, two = high[axis] + MORE - at;
            if (fabsf(way) < 1e-4f) {
                to = one <= 0 && two >= 0 ? to : -1e6f;
                continue;
            }
            from = fmaxf(from, fminf(one / way, two / way));
            to = fminf(to, fmaxf(one / way, two / way));
        }
        if (from <= to) {
            return true;
        }
    }
    return stirs->everywhere;
}

/* Lists the runs of the seen pages that hold a face that may point at the camera, nearest ring
   first, so that the depth test hides a face behind a nearer one before its fragments are shaded,
   those of the pages of ladders' faces apart. A count of each ring orders them in two passes, which a
   comparison sort of thousands of pages each frame would not. */
static void list_runs(TerrainCull *cull, const MorkPosition *eye, uint32_t seen, uint32_t starts[TERRAIN_RINGS + 1])
{
    for (uint32_t ring = 0; ring < TERRAIN_RINGS; ring++) {
        starts[ring + 1] += starts[ring];
    }
    for (uint32_t at = 0; at < seen; at++) {
        cull->seen_order[starts[cull->seen_pages[at].ring]++] = at;
    }
    cull->drawn_count = 0;
    cull->ladder_count = 0;
    cull->natural_count = 0;
    cull->even_count = 0;
    cull->dark_count = 0;
    cull->natural_near = cull->even_near = 0;
    for (uint32_t at = 0; at < seen; at++) {
        const TerrainSeenPage *seen_page = &cull->seen_pages[cull->seen_order[at]];
        uint32_t page = seen_page->page, facing = seen_page->facing;
        uint32_t word = (uint32_t)cull->page_headers[(size_t)page * TERRAIN_HEADER_INTS + 3];
        bool ladders = (word & MORK_PAGE_LADDERS) != 0;
        uint32_t *runs = ladders ? cull->ladder_runs : cull->drawn_runs;
        uint32_t *count = ladders ? &cull->ladder_count : &cull->drawn_count;
        uint32_t facings = word >> MORK_PAGE_COUNT_BITS;
        float from_low[3] = {}, low[3], high[3];
        bool stirs = false;
        if (cull->facets != nullptr) {
            const FacetBox *box = &cull->facets->boxes[page];
            terrain_chunk_box(eye, &cull->page_headers[(size_t)page * TERRAIN_HEADER_INTS], low, high);
            for (int axis = 0; axis < 3; axis++) {
                from_low[axis] = -low[axis];
                high[axis] = low[axis] + box->high[axis];
                low[axis] += box->low[axis];
            }
            stirs = stirred(&cull->stirs, low, high);
        }
        for (uint32_t run = 0; run < TERRAIN_PAGE_RUNS; run++) {
            uint32_t of = facings >> (run * MORK_FACES) & TERRAIN_FACINGS_MASK;
            uint32_t number = page * TERRAIN_PAGE_RUNS + run;
            if (cull->facets != nullptr && !ladders && of != 0) {
                const FacetRun *facets = &cull->facets->runs[number];
                if (!facets->known) {
                    cull->drawn_runs[cull->drawn_count++] = number | TERRAIN_RUN_AS_MESHED;
                } else if (run_may_see(facets, from_low)) {
                    if (facets->even && facets->dark && !stirs) {
                        cull->dark_runs[cull->dark_count++] = number | TERRAIN_RUN_DARK;
                    } else if (facets->even && !stirs) {
                        cull->even_runs[cull->even_count++] = number | (facets->mixed ? TERRAIN_RUN_MIXED : 0);
                    } else if (facets->natural) {
                        cull->natural_runs[cull->natural_count++] = number;
                    } else {
                        cull->drawn_runs[cull->drawn_count++] = number;
                    }
                }
            } else if ((of & facing) != 0) {
                runs[(*count)++] = number;
            }
        }
        if (seen_page->ring < TERRAIN_NEAR_RINGS) {
            cull->natural_near = cull->natural_count;
            cull->even_near = cull->even_count;
        }
    }
    /* The dark after the rest, which hides nearly all of it. */
    memcpy(&cull->even_runs[cull->even_count], cull->dark_runs, cull->dark_count * sizeof *cull->dark_runs);
    cull->even_count += cull->dark_count;
}

/* The box as far as faces that stray may lie: the look study's farthest, a coarse one's. */
static void widen(const TerrainCull *cull, float low[3], float high[3])
{
    for (int axis = 0; cull->facets != nullptr && axis < 3; axis++) {
        low[axis] -= 2;
        high[axis] += 2;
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
   lists. */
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
        widen(cull, low, high);
        if (!frustum_may_see(&frustum, low, high)) {
            continue;
        }
        /* The chunk tested last, and what its test found: its ring, whether it may be seen, and
           the facings that may point at the eye. */
        const int32_t *chunk = nullptr;
        uint32_t ring = 0, facing = 0;
        bool chunk_seen = false;
        uint32_t left = cull->live_count - examined;
        left = sector->pages < left ? sector->pages : left;
        for (uint32_t page = sector->first; left > 0 && page < cull->page_count; left--) {
            examined++;
            const int32_t *header = &cull->page_headers[(size_t)page * TERRAIN_HEADER_INTS];
            if (chunk == nullptr || memcmp(header, chunk, 3 * sizeof *header) != 0) {
                chunk = header;
                terrain_chunk_box(eye, header, low, high);
                facing = facing_eye(low, high);
                for (int axis = 0; cull->facets != nullptr && axis < 3; axis++) {
                    high[axis] = low[axis] + cull->facets->boxes[page].high[axis];
                    low[axis] += cull->facets->boxes[page].low[axis];
                }
                chunk_seen = frustum_may_see(&frustum, low, high);
                uint64_t farthest = 0;
                for (int axis = 0; axis < 3; axis++) {
                    int64_t chunks = (int64_t)header[axis] - eye->chunk[axis];
                    uint64_t across = (uint64_t)(chunks < 0 ? -chunks : chunks);
                    farthest = across > farthest ? across : farthest;
                }
                /* The last ring catches every page past it (TERRAIN_RINGS). */
                ring = farthest < TERRAIN_RINGS ? (uint32_t)farthest : TERRAIN_RINGS - 1;
            }
            if (chunk_seen) {
                starts[ring + 1]++;
                cull->seen_pages[seen++] = (TerrainSeenPage){ .page = page, .ring = ring, .facing = facing };
            }
            page = cull->next_live[page];
        }
    }
    cull->examined = examined;
    list_runs(cull, eye, seen, starts);
}

uint32_t terrain_cull_runs(const TerrainCull *cull)
{
    return cull->drawn_count + cull->ladder_count + cull->natural_count + cull->even_count;
}
