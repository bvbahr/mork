/* The terrain's sector cull against the page-by-page cull it replaced, over a scripted view of a held
   volume of the base set's shape (unit_test.h): both list the same runs in every ring, nearest ring
   first, those of the pages of ladders' faces and of trim apart, and every run in the list its page's flag
   says, trim by a box wider than its chunk's;
   with cracks in some chunks, each of their runs is listed once, with its chunk's grid, and apart
   from the rest but for ladders';
   pages added in sectors behind the camera add none to the pages the sector cull examines;
   every chunk's box lies inside its sector's as rounded; a slope on its chunk's floor is listed for
   every view that shows it; a view whose counts do not hold is refused; and a chain that breaks the core's word is walked no further than the live pages. */

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "terrain_cull.h"
#include "test_check.h"
#include "unit_test.h"

constexpr float PI = 3.14159265358979f;
/* The base set's picture (content/local/view.ts). */
constexpr float ASPECT = 16.0f / 9.0f;

/* The base set's held volume (content/local/client.ts): 35 by 13 by 35 chunks around the
   eye's, of three pages a chunk out to 48 m, two out to 96 m and one beyond, with about a quarter of
   the chunks, air or solid, holding none, and one chunk in LADDER_CHUNKS of the rest ending in a page
   of ladders' faces, and one in TRIM_CHUNKS of those that do not in one of trim. */
enum { HALF_WIDTH = 17, HALF_HEIGHT = 6, NEAR_CHUNKS = 6, MIDDLE_CHUNKS = 12, LADDER_CHUNKS = 8, TRIM_CHUNKS = 8 };
enum { HELD_CHUNKS = (2 * HALF_WIDTH + 1) * (2 * HALF_WIDTH + 1) * (2 * HALF_HEIGHT + 1) };
/* Room for the volume's pages and those added behind the camera. */
enum { PAGES = 3 * HELD_CHUNKS + 4096 };
/* The sectors a test world indexes, by key, from -SECTOR_REACH up on each axis. */
enum { SECTOR_REACH = 12, SECTOR_SPAN = 2 * SECTOR_REACH };

/* The live pages as the core keeps them (MorkTerrain), and as the flat list the oracle walks. */
typedef struct TestWorld {
    int32_t headers[PAGES * TERRAIN_HEADER_INTS];
    uint32_t next_live[PAGES];
    uint32_t live[PAGES];
    uint32_t live_count;
    MorkTerrainSector sectors[HELD_CHUNKS];
    uint32_t sector_count;
    /* Each sector's place in `sectors` plus one, by key; 0 for none. */
    uint32_t sector_at[SECTOR_SPAN][SECTOR_SPAN][SECTOR_SPAN];
    /* The pages not yet live, taken in a shuffled order as the workers hand them out. */
    uint32_t pool[PAGES];
    uint32_t pooled;
    uint64_t seed;
    /* The chunks with cracks, in their positions' order, as the core lists them. */
    MorkCrackedChunk cracked[MORK_CRACKED_CHUNKS];
    uint32_t cracked_chunks;
    /* The oracle's lists, the runs of the pages of ladders' faces apart, those of trim and those of
       chunks with cracks, and how many such chunks the runs listed are of. */
    TerrainSeenPage seen_pages[PAGES];
    uint32_t seen_order[PAGES];
    uint32_t runs[PAGES * TERRAIN_PAGE_RUNS];
    uint32_t cracked_runs[PAGES * TERRAIN_PAGE_RUNS];
    uint32_t ladder_runs[PAGES * TERRAIN_PAGE_RUNS];
    uint32_t trim_runs[PAGES * TERRAIN_PAGE_RUNS];
    uint32_t cracked_trim_runs[PAGES * TERRAIN_PAGE_RUNS];
    bool grid_listed[MORK_CRACKED_CHUNKS + 1];
} TestWorld;

/* The page of a listed run, its chunk's grid taken off. */
static uint32_t page_of(uint32_t run)
{
    return (run & ((1u << TERRAIN_GRID_SHIFT) - 1)) / TERRAIN_PAGE_RUNS;
}

static uint32_t random_below(TestWorld *world, uint32_t below)
{
    world->seed ^= world->seed << 13;
    world->seed ^= world->seed >> 7;
    world->seed ^= world->seed << 17;
    return (uint32_t)(world->seed % below);
}

static int32_t floor_div(int32_t a, int32_t b)
{
    return a / b - (a % b != 0 && (a < 0) != (b < 0));
}

static void world_init(TestWorld *world)
{
    memset(world, 0, sizeof *world);
    world->seed = 0x9e3779b97f4a7c15ull;
    for (uint32_t page = 0; page < PAGES; page++) {
        world->pool[page] = page;
        world->next_live[page] = MORK_NO_PAGE;
    }
    for (uint32_t at = PAGES - 1; at > 0; at--) {
        uint32_t other = random_below(world, at + 1);
        uint32_t page = world->pool[at];
        world->pool[at] = world->pool[other];
        world->pool[other] = page;
    }
    world->pooled = PAGES;
}

/* Makes `count` pages of a mesh of `chunk` live, as the core does: together at the head of their
   sector's chain. Each run holds faces of facings drawn at random, and the last page has
   the flag `last`: MORK_PAGE_LADDERS, MORK_PAGE_TRIM or 0, as a mesh's ladders and trim are paged last. */
static void show(TestWorld *world, const int32_t chunk[3], uint32_t count, uint32_t last)
{
    int32_t key[3];
    for (int axis = 0; axis < 3; axis++) {
        key[axis] = floor_div(chunk[axis], MORK_SECTOR_CHUNKS);
    }
    uint32_t *at = &world->sector_at[key[0] + SECTOR_REACH][key[1] + SECTOR_REACH][key[2] + SECTOR_REACH];
    if (*at == 0) {
        world->sectors[world->sector_count++] = (MorkTerrainSector){
            .low = { key[0] * MORK_SECTOR_CHUNKS, key[1] * MORK_SECTOR_CHUNKS, key[2] * MORK_SECTOR_CHUNKS },
            .first = MORK_NO_PAGE,
        };
        *at = world->sector_count;
    }
    MorkTerrainSector *sector = &world->sectors[*at - 1];
    uint32_t after = MORK_NO_PAGE;
    for (uint32_t made = 0; made < count; made++) {
        uint32_t page = world->pool[--world->pooled];
        int32_t *header = &world->headers[(size_t)page * TERRAIN_HEADER_INTS];
        uint32_t facings = 0;
        for (uint32_t run = 0; run < TERRAIN_PAGE_RUNS; run++) {
            facings |= random_below(world, TERRAIN_FACINGS_MASK + 1) << (run * MORK_FACES);
        }
        header[0] = chunk[0];
        header[1] = chunk[1];
        header[2] = chunk[2];
        uint32_t flag = made == count - 1 ? last : 0;
        header[3] = (int32_t)((MORK_PAGE_QUADS - 1) | facings << MORK_PAGE_COUNT_BITS | flag);
        if (after == MORK_NO_PAGE) {
            world->next_live[page] = sector->first;
            sector->first = page;
        } else {
            world->next_live[page] = world->next_live[after];
            world->next_live[after] = page;
        }
        after = page;
        sector->pages++;
        sector->trim_pages += flag == MORK_PAGE_TRIM ? 1 : 0;
        world->live[world->live_count++] = page;
    }
}

/* The held volume around chunk 0, which spans both sides of zero on every axis. */
static void hold_volume(TestWorld *world)
{
    for (int32_t x = -HALF_WIDTH; x <= HALF_WIDTH; x++) {
        for (int32_t y = -HALF_HEIGHT; y <= HALF_HEIGHT; y++) {
            for (int32_t z = -HALF_WIDTH; z <= HALF_WIDTH; z++) {
                if (random_below(world, 4) == 0) {
                    continue;
                }
                int32_t across = abs(x) > abs(z) ? abs(x) : abs(z);
                uint32_t pages = across <= NEAR_CHUNKS ? 3 : across <= MIDDLE_CHUNKS ? 2 : 1;
                uint32_t last = random_below(world, LADDER_CHUNKS) == 0 ? MORK_PAGE_LADDERS
                              : random_below(world, TRIM_CHUNKS) == 0  ? MORK_PAGE_TRIM
                                                                       : 0;
                show(world, (const int32_t[3]){ x, y, z }, pages, last);
            }
        }
    }
}

/* What the core would hand out for the world: every live page listed as changed, so its header is
   taken. */
static MorkTerrain terrain_of(const TestWorld *world)
{
    return (MorkTerrain){
        .page_count = PAGES,
        .page_headers = world->headers,
        .dirty = world->live,
        .dirty_count = world->live_count,
        .sectors = world->sectors,
        .sector_count = world->sector_count,
        .next_live = world->next_live,
        .live_count = world->live_count,
    };
}

static uint32_t facing_eye(const float low[3], const float high[3])
{
    uint32_t facings = 0;
    for (int axis = 0; axis < 3; axis++) {
        facings |= (high[axis] >= 0 ? 1u : 0u) << (2 * axis);
        facings |= (low[axis] <= 0 ? 1u : 0u) << (2 * axis + 1);
    }
    return facings;
}

/* The oracle: the page-by-page cull the client ran before the live pages were grouped by sector
   from the flat list, every live page's box tested in that list's order. It is kept here,
   not in the client, so the game has one cull. It repeats the cull's ring, facing and run rules, so
   a change to how the cull lists runs changes this with it. Lists in `runs`, `cracked_runs` for
   chunks with cracks, `ladder_runs` for the pages of ladders' faces and `trim_runs` for those of trim,
   or `cracked_trim_runs` in chunks with cracks, marks their grids in `grid_listed`, and says how many in `counts`. */
typedef struct ListCounts {
    uint32_t others, cracked, ladders, trim, cracked_trim;
} ListCounts;

static void oracle_list(TestWorld *world, const Camera *camera, float aspect, ListCounts *counts)
{
    Frustum frustum;
    camera_frustum(camera, aspect, &frustum);
    uint32_t starts[TERRAIN_RINGS + 1] = { 0 };
    uint32_t seen = 0;
    for (uint32_t at = 0; at < world->live_count; at++) {
        uint32_t page = world->live[at];
        const int32_t *header = &world->headers[(size_t)page * TERRAIN_HEADER_INTS];
        float low[3], high[3];
        uint32_t ring = 0;
        for (int axis = 0; axis < 3; axis++) {
            int32_t chunks = header[axis] - camera->eye.chunk[axis];
            low[axis] = (float)chunks * (float)MORK_CHUNK_EDGE_METRES - camera->eye.offset[axis];
            high[axis] = low[axis] + (float)MORK_CHUNK_EDGE_METRES;
            uint32_t across = (uint32_t)(chunks < 0 ? -chunks : chunks);
            ring = across > ring ? across : ring;
            if (((uint32_t)header[3] & MORK_PAGE_TRIM) != 0) {
                low[axis] -= TERRAIN_TRIM_METRES;
                high[axis] += TERRAIN_TRIM_METRES;
            }
        }
        if (!frustum_may_see(&frustum, low, high)) {
            continue;
        }
        ring = ring < TERRAIN_RINGS ? ring : TERRAIN_RINGS - 1;
        starts[ring + 1]++;
        world->seen_pages[seen++] = (TerrainSeenPage){ .page = page, .ring = ring, .facing = facing_eye(low, high) };
    }
    for (uint32_t ring = 0; ring < TERRAIN_RINGS; ring++) {
        starts[ring + 1] += starts[ring];
    }
    for (uint32_t at = 0; at < seen; at++) {
        world->seen_order[starts[world->seen_pages[at].ring]++] = at;
    }
    *counts = (ListCounts){ 0 };
    memset(world->grid_listed, 0, sizeof world->grid_listed);
    for (uint32_t at = 0; at < seen; at++) {
        const TerrainSeenPage *seen_page = &world->seen_pages[world->seen_order[at]];
        uint32_t page = seen_page->page, facing = seen_page->facing;
        uint32_t word = (uint32_t)world->headers[(size_t)page * TERRAIN_HEADER_INTS + 3];
        bool ladders = (word & MORK_PAGE_LADDERS) != 0;
        uint32_t facings = word >> MORK_PAGE_COUNT_BITS;
        uint32_t grid = 0;
        for (uint32_t chunk = 0; chunk < world->cracked_chunks; chunk++) {
            const int32_t *header = &world->headers[(size_t)page * TERRAIN_HEADER_INTS];
            if (memcmp(world->cracked[chunk].chunk, header, sizeof world->cracked[chunk].chunk) == 0) {
                grid = world->cracked[chunk].grid;
            }
        }
        for (uint32_t run = 0; run < TERRAIN_PAGE_RUNS; run++) {
            if ((facings >> (run * MORK_FACES) & TERRAIN_FACINGS_MASK & facing) != 0) {
                uint32_t listed = (page * TERRAIN_PAGE_RUNS + run) | grid << TERRAIN_GRID_SHIFT;
                world->grid_listed[grid] = true;
                if (ladders) {
                    world->ladder_runs[counts->ladders++] = listed;
                } else if ((word & MORK_PAGE_TRIM) != 0 && grid != 0) {
                    world->cracked_trim_runs[counts->cracked_trim++] = listed;
                } else if ((word & MORK_PAGE_TRIM) != 0) {
                    world->trim_runs[counts->trim++] = listed;
                } else if (grid != 0) {
                    world->cracked_runs[counts->cracked++] = listed;
                } else {
                    world->runs[counts->others++] = listed;
                }
            }
        }
    }
}

/* The ring of the chunk of `run`'s page around the eye's. */
static uint32_t ring_of(const TestWorld *world, const Camera *camera, uint32_t run)
{
    const int32_t *header = &world->headers[(size_t)page_of(run) * TERRAIN_HEADER_INTS];
    uint32_t ring = 0;
    for (int axis = 0; axis < 3; axis++) {
        int32_t chunks = header[axis] - camera->eye.chunk[axis];
        uint32_t across = (uint32_t)(chunks < 0 ? -chunks : chunks);
        ring = across > ring ? across : ring;
    }
    return ring < TERRAIN_RINGS ? ring : TERRAIN_RINGS - 1;
}

static int compare_keys(const void *a, const void *b)
{
    uint64_t x = *(const uint64_t *)a, y = *(const uint64_t *)b;
    return (x > y) - (x < y);
}

/* Each run of `runs` as its ring above it, sorted, after checking the rings never decrease; false
   when they do. */
static bool ring_keys(const TestWorld *world, const Camera *camera, const uint32_t *runs, uint32_t count,
                      uint64_t *keys)
{
    bool ordered = true;
    uint32_t last = 0;
    for (uint32_t at = 0; at < count; at++) {
        uint32_t ring = ring_of(world, camera, runs[at]);
        ordered = ordered && ring >= last;
        last = ring;
        keys[at] = (uint64_t)ring << 32 | runs[at];
    }
    qsort(keys, count, sizeof *keys, compare_keys);
    return ordered;
}

static uint64_t sector_keys[PAGES * TERRAIN_PAGE_RUNS];
static uint64_t oracle_keys[PAGES * TERRAIN_PAGE_RUNS];

/* Checks the sector cull's `runs` and the oracle's `oracle_runs`, the `kind` of `what`'s view, are
   the same runs in every ring, nearest first, each of a page whose flag is `flag`. */
static void same_list(const TestWorld *world, const Camera *camera, const char *what, const char *kind,
                      const uint32_t *runs, uint32_t count, const uint32_t *oracle_runs, uint32_t oracle_count,
                      uint32_t flag)
{
    bool ordered = ring_keys(world, camera, runs, count, sector_keys);
    bool oracle_ordered = ring_keys(world, camera, oracle_runs, oracle_count, oracle_keys);
    check(ordered && oracle_ordered, "%s, %s: the rings never decrease, sector cull %d, oracle %d", what, kind,
          ordered, oracle_ordered);
    bool same = count == oracle_count && memcmp(sector_keys, oracle_keys, count * sizeof *sector_keys) == 0;
    check(same, "%s, %s: the sector cull lists the oracle's runs ring by ring: %u runs, the oracle %u", what, kind,
          (unsigned)count, (unsigned)oracle_count);
    uint32_t misplaced = 0;
    for (uint32_t at = 0; at < count; at++) {
        uint32_t word = (uint32_t)world->headers[(size_t)page_of(runs[at]) * TERRAIN_HEADER_INTS + 3];
        misplaced += (word & (MORK_PAGE_LADDERS | MORK_PAGE_TRIM)) != flag;
    }
    check(misplaced == 0, "%s, %s: every run is of a page its flag puts there: %u are not", what, kind,
          (unsigned)misplaced);
}

/* Culls `camera`'s view both ways and checks the two list the same runs in every ring, nearest
   first, those of the pages of ladders' faces and of trim apart; `what` names the view. */
static void same_runs(TestWorld *world, TerrainCull *cull, const Camera *camera, const char *what)
{
    terrain_cull_list(cull, camera, ASPECT);
    ListCounts counts;
    oracle_list(world, camera, ASPECT, &counts);
    same_list(world, camera, what, "other runs", cull->drawn_runs, cull->drawn_count, world->runs, counts.others, 0);
    same_list(world, camera, what, "cracked runs", cull->cracked_runs, cull->cracked_count, world->cracked_runs,
              counts.cracked, 0);
    same_list(world, camera, what, "ladder runs", cull->ladder_runs, cull->ladder_count, world->ladder_runs,
              counts.ladders, MORK_PAGE_LADDERS);
    same_list(world, camera, what, "trim runs", cull->trim_runs, cull->trim_count, world->trim_runs, counts.trim,
              MORK_PAGE_TRIM);
    same_list(world, camera, what, "cracked trim runs", cull->cracked_trim_runs, cull->cracked_trim_count,
              world->cracked_trim_runs, counts.cracked_trim, MORK_PAGE_TRIM);
    uint32_t grids = 0;
    for (uint32_t grid = 1; grid <= MORK_CRACKED_CHUNKS; grid++) {
        grids += world->grid_listed[grid];
    }
    check(cull->cracked_listed == grids, "%s: the runs listed are of %u chunks with cracks, the oracle %u", what,
          (unsigned)cull->cracked_listed, (unsigned)grids);
}

/* A camera with the base set's lens (content/local/view.ts) at `chunk` and `offset`, facing
   `yaw` from +z toward +x and `pitch` above level, in degrees. */
static Camera camera_at(const int32_t chunk[3], const float offset[3], float yaw, float pitch)
{
    Camera camera = { .fov_y = 70.0f * PI / 180.0f, .near = 0.1f, .far = 128.0f };
    memcpy(camera.eye.chunk, chunk, sizeof camera.eye.chunk);
    memcpy(camera.eye.offset, offset, sizeof camera.eye.offset);
    camera_facing(yaw * PI / 180.0f, pitch * PI / 180.0f, camera.forward);
    return camera;
}

/* Every heading at several pitches, up to the steep ones the visit takes, from `chunk` and
   `offset`. */
static void turn_around(TestWorld *world, TerrainCull *cull, const char *where, const int32_t chunk[3],
                        const float offset[3], int headings)
{
    static const float pitches[] = { -69.0f, -35.0f, 0.0f, 20.0f, 69.0f };
    for (size_t p = 0; p < sizeof pitches / sizeof *pitches; p++) {
        for (int h = 0; h < headings; h++) {
            float yaw = 360.0f * (float)h / (float)headings;
            Camera camera = camera_at(chunk, offset, yaw, pitches[p]);
            char what[128];
            snprintf(what, sizeof what, "%s, heading %.1f, pitch %.0f", where, (double)yaw, (double)pitches[p]);
            same_runs(world, cull, &camera, what);
        }
    }
}

/* Cracks in as many chunks around the eye's as the core lists, a whole side of them and every other
   one past it, some holding ladders and some no page: their runs are listed apart, each once, and those
   of the rest as before. */
static void cracked_chunks_are_listed_apart(TestWorld *world, TerrainCull *cull)
{
    for (int32_t x = -3, odd = 0; x <= 3; x++) {
        for (int32_t y = -2; y <= 2; y++) {
            for (int32_t z = -3; z <= 3; z++, odd ^= 1) {
                if ((odd != 0 || x == -3) && world->cracked_chunks < MORK_CRACKED_CHUNKS) {
                    world->cracked[world->cracked_chunks] =
                        (MorkCrackedChunk){ .chunk = { x, y, z }, .grid = world->cracked_chunks + 1 };
                    world->cracked_chunks++;
                }
            }
        }
    }
    check(world->cracked_chunks == MORK_CRACKED_CHUNKS, "%u chunks cracked", (unsigned)world->cracked_chunks);
    terrain_cull_crack(cull, world->cracked, world->cracked_chunks);
    turn_around(world, cull, "with cracks, among them", (const int32_t[3]){ 0, 0, 0 },
                (const float[3]){ 1.0f, 2.0f, 3.0f }, 8);
    turn_around(world, cull, "with cracks, from afar", (const int32_t[3]){ -9, 1, -9 }, (const float[3]){ 0 }, 8);
    Camera camera = camera_at((const int32_t[3]){ -9, 0, -9 }, (const float[3]){ 0 }, 45.0f, 0.0f);
    terrain_cull_list(cull, &camera, ASPECT);
    check(cull->cracked_count > 100 && cull->cracked_trim_count > 10 && cull->cracked_listed > 20
              && cull->drawn_count > 100 && cull->trim_count > 10,
          "a view draws %u runs and %u of trim of %u chunks with cracks and %u and %u of the rest",
          (unsigned)cull->cracked_count, (unsigned)cull->cracked_trim_count, (unsigned)cull->cracked_listed,
          (unsigned)cull->drawn_count, (unsigned)cull->trim_count);
    world->cracked_chunks = 0;
    terrain_cull_crack(cull, world->cracked, 0);
    same_runs(world, cull, &camera, "with the cracks gone");
}

/* Pages added in sectors behind the camera, inside the held volume and past it, change nothing the
   sector cull examines or lists. */
static void behind_adds_nothing(TestWorld *world, TerrainCull *cull)
{
    const int32_t chunk[3] = { 1, 0, 2 };
    const float offset[3] = { 3.0f, 1.5f, 0.25f };
    /* Facing +z, level: every sector wholly below z = 0 lies behind the near plane. */
    Camera camera = camera_at(chunk, offset, 0.0f, 0.0f);
    MorkTerrain terrain = terrain_of(world);
    check(terrain_cull_take(cull, &terrain), "the volume is taken");
    terrain_cull_list(cull, &camera, ASPECT);
    uint32_t examined = cull->examined, drawn = terrain_cull_runs(cull), live = world->live_count;
    check(cull->drawn_count > 0 && cull->ladder_count > 0 && cull->trim_count > 0,
          "the view draws %u runs, %u of ladders and %u of trim", (unsigned)cull->drawn_count,
          (unsigned)cull->ladder_count, (unsigned)cull->trim_count);
    for (int32_t z = -16; z < 0; z++) {
        for (int32_t x = -24; x <= 24; x += 2) {
            show(world, (const int32_t[3]){ x, z % 5, z - 12 }, 3, x % 3 == 0 ? MORK_PAGE_LADDERS : 0);
        }
    }
    terrain = terrain_of(world);
    check(terrain_cull_take(cull, &terrain), "the pages added are taken");
    terrain_cull_list(cull, &camera, ASPECT);
    check(world->live_count > live + 1000, "%u pages are added behind", (unsigned)(world->live_count - live));
    check(cull->examined == examined && terrain_cull_runs(cull) == drawn,
          "pages behind the camera add none to the %u examined, %u runs drawn: %u examined, %u runs",
          (unsigned)examined, (unsigned)drawn, (unsigned)cull->examined, (unsigned)terrain_cull_runs(cull));
    check(examined < live, "the sector cull examines %u of %u live pages, those of the sectors seen",
          (unsigned)examined, (unsigned)live);
    same_runs(world, cull, &camera, "with pages behind the camera");
}

/* A view whose counts do not hold is refused, and copied nothing. */
static void counts_are_checked(TestWorld *world, TerrainCull *cull)
{
    MorkTerrain terrain = terrain_of(world);
    check(terrain_cull_take(cull, &terrain), "a view that holds is taken");
    /* Each view refused links every page to page 0, so a copy of it would show. */
    static uint32_t other_links[PAGES];
    const uint32_t past_the_pages[] = { 5, PAGES };
    struct {
        const char *what;
        MorkTerrain terrain;
    } refused[6];
    for (size_t at = 0; at < sizeof refused / sizeof *refused; at++) {
        refused[at].terrain = terrain_of(world);
        refused[at].terrain.next_live = other_links;
    }
    refused[0].what = "more sectors than chunks held";
    refused[0].terrain.sector_count = cull->sector_capacity + 1;
    refused[1].what = "sectors whose pages do not add up to the live ones";
    refused[1].terrain.live_count -= 1;
    refused[2].what = "more live pages than the session's";
    refused[2].terrain.live_count = PAGES + 1;
    refused[3].what = "another session's pages";
    refused[3].terrain.page_count = PAGES - 1;
    refused[4].what = "more pages changed than the session's";
    refused[4].terrain.dirty_count = PAGES + 1;
    refused[5].what = "a page changed past the session's";
    refused[5].terrain.dirty = past_the_pages;
    refused[5].terrain.dirty_count = 2;
    for (size_t at = 0; at < sizeof refused / sizeof *refused; at++) {
        check(!terrain_cull_take(cull, &refused[at].terrain), "%s are refused", refused[at].what);
    }
    bool kept = cull->sector_count == world->sector_count && cull->live_count == world->live_count
             && memcmp(cull->next_live, world->next_live, sizeof world->next_live) == 0;
    check(kept, "a refused view copies nothing");
}

/* Every chunk's box lies inside its sector's as rounded, wherever the eye is in its chunk and
   however far the sector lies, so a sector rejected holds no page the page's own test would see.
   The eye's offsets sweep up to just under the edge, where the subtraction rounds most. */
static void sector_boxes_hold_their_chunks(void)
{
    static TestWorld draws;
    draws.seed = 0x2545f4914f6cdd1dull;
    uint32_t outside = 0, tried = 0;
    for (int sweep = 0; sweep < 20000; sweep++) {
        MorkPosition eye = { .chunk = { 0, 0, 0 } };
        int32_t sector[3];
        for (int axis = 0; axis < 3; axis++) {
            /* The edge's last float below it, or an offset drawn to a float's precision across the
               chunk, so that the subtractions round. */
            float fraction = (float)random_below(&draws, 1u << 24) / (float)(1u << 24);
            eye.offset[axis] = random_below(&draws, 8) == 0 ? nextafterf((float)MORK_CHUNK_EDGE_METRES, 0.0f)
                                                            : fraction * (float)MORK_CHUNK_EDGE_METRES;
            sector[axis] = ((int32_t)random_below(&draws, 64) - 32) * MORK_SECTOR_CHUNKS;
        }
        float low[3], high[3];
        terrain_sector_box(&eye, sector, low, high);
        for (int32_t chunk = 0; chunk < MORK_SECTOR_CHUNKS * MORK_SECTOR_CHUNKS * MORK_SECTOR_CHUNKS; chunk++) {
            const int32_t at[3] = {
                sector[0] + chunk % MORK_SECTOR_CHUNKS,
                sector[1] + chunk / MORK_SECTOR_CHUNKS % MORK_SECTOR_CHUNKS,
                sector[2] + chunk / (MORK_SECTOR_CHUNKS * MORK_SECTOR_CHUNKS),
            };
            float chunk_low[3], chunk_high[3];
            terrain_chunk_box(&eye, at, chunk_low, chunk_high);
            for (int axis = 0; axis < 3; axis++) {
                outside += chunk_low[axis] < low[axis] || chunk_high[axis] > high[axis];
            }
            tried++;
        }
    }
    check(outside == 0, "every chunk's box lies inside its sector's: %u corners of %u chunks outside",
          (unsigned)outside, (unsigned)tried);
}

/* A slope on its chunk's floor, at the chunk's far corner, as the mesher makes it: its voxel, its
   rises in FLOOR_SLOPE_RISE_ONEths of a voxel by corner (2u + v, u along x, v along z), its triangles
   split along the main diagonal, and the facings the core's header of its page says its run has.
   core/src/session.rs holds these four lines to the core. */
static const int32_t floor_slope_voxel[3] = { 15, 0, 15 };
static const int32_t floor_slope_rises[4] = { 0, 16, 48, 64 };
constexpr int32_t FLOOR_SLOPE_RISE_ONE = 64;
constexpr uint32_t FLOOR_SLOPE_FACINGS = 0x19;

/* The floor slope's run is listed for every view that shows a corner of a triangle facing the eye:
   at the frustum's edges, with its chunk the last of its sector so that its far corners lie on the
   sector's face, and from under the chunk's floor. Every corner lies in its chunk's box, which is
   all the cull tests. */
static void a_floor_slope_is_seen_at_a_frustum_s_and_a_sector_s_edge(TerrainCull *cull)
{
    static TestWorld alone;
    world_init(&alone);
    const int32_t chunk[3] = { MORK_SECTOR_CHUNKS - 1, 0, MORK_SECTOR_CHUNKS - 1 };
    show(&alone, chunk, 1, false);
    alone.headers[(size_t)alone.live[0] * TERRAIN_HEADER_INTS + 3] =
        (int32_t)(FLOOR_SLOPE_FACINGS << MORK_PAGE_COUNT_BITS);
    MorkTerrain terrain = terrain_of(&alone);
    check(terrain_cull_take(cull, &terrain), "the floor slope's page is taken");

    const float edge = (float)MORK_CHUNK_EDGE_METRES;
    const float voxel = edge / (float)MORK_CHUNK_EDGE_VOXELS;
    /* The corners, in metres from the chunk's low corner. */
    float corners[4][3];
    for (int corner = 0; corner < 4; corner++) {
        corners[corner][0] = (float)(floor_slope_voxel[0] + corner / 2) * voxel;
        corners[corner][1] =
            ((float)floor_slope_voxel[1] + (float)floor_slope_rises[corner] / (float)FLOOR_SLOPE_RISE_ONE) * voxel;
        corners[corner][2] = (float)(floor_slope_voxel[2] + corner % 2) * voxel;
    }
    static const int triangles[2][3] = { { 0, 1, 3 }, { 0, 2, 3 } };
    /* Eyes, in metres from the slope's voxel: on the sides it falls toward and climbs toward, above
       the chunk's floor and under it. */
    static const float eyes[][3] = {
        { -6.0f, -2.0f, -5.0f },  { -6.0f, 3.0f, -5.0f }, { -20.0f, -4.0f, 0.3f },
        { 0.2f, -0.5f, -12.0f }, { 5.0f, -2.0f, 4.0f },  { 5.0f, 3.0f, 4.0f },
    };
    static const float pitches[] = { -60.0f, -35.0f, -10.0f, 0.0f, 15.0f, 40.0f, 69.0f };
    uint32_t outside = 0, missed = 0, shown = 0, at_an_edge = 0, under_the_floor = 0, unlisted = 0;
    for (size_t e = 0; e < sizeof eyes / sizeof *eyes; e++) {
        int32_t eye_chunk[3];
        float offset[3];
        for (int axis = 0; axis < 3; axis++) {
            float at = (float)chunk[axis] * edge + (float)floor_slope_voxel[axis] * voxel + eyes[e][axis];
            eye_chunk[axis] = (int32_t)floorf(at / edge);
            offset[axis] = at - (float)eye_chunk[axis] * edge;
        }
        for (size_t p = 0; p < sizeof pitches / sizeof *pitches; p++) {
            bool seen_before = false;
            for (int heading = 0; heading <= 360; heading++) {
                Camera camera = camera_at(eye_chunk, offset, (float)heading, pitches[p]);
                Frustum frustum;
                camera_frustum(&camera, ASPECT, &frustum);
                float low[3], high[3];
                terrain_chunk_box(&camera.eye, chunk, low, high);
                /* The corners as the eye has them. */
                float at[4][3];
                for (int corner = 0; corner < 4; corner++) {
                    for (int axis = 0; axis < 3; axis++) {
                        at[corner][axis] = low[axis] + corners[corner][axis];
                        outside += at[corner][axis] < low[axis] || at[corner][axis] > high[axis];
                    }
                }
                bool seen = false;
                for (int t = 0; t < 2; t++) {
                    const float *a = at[triangles[t][0]], *b = at[triangles[t][1]], *c = at[triangles[t][2]];
                    float u[3], v[3];
                    for (int axis = 0; axis < 3; axis++) {
                        u[axis] = b[axis] - a[axis];
                        v[axis] = c[axis] - a[axis];
                    }
                    float normal[3] = { u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2],
                                        u[0] * v[1] - u[1] * v[0] };
                    float up = normal[1] > 0 ? 1.0f : -1.0f;
                    /* The eye is at the origin. */
                    if (-up * (normal[0] * a[0] + normal[1] * a[1] + normal[2] * a[2]) <= 0.001f) {
                        continue;
                    }
                    for (int i = 0; i < 3; i++) {
                        const float *point = at[triangles[t][i]];
                        seen = seen || frustum_may_see(&frustum, point, point);
                    }
                }
                terrain_cull_list(cull, &camera, ASPECT);
                missed += seen && cull->drawn_count != 1;
                unlisted += cull->drawn_count == 0;
                shown += seen;
                at_an_edge += heading > 0 && seen != seen_before;
                under_the_floor += seen && low[1] > 0;
                seen_before = seen;
            }
        }
    }
    check(outside == 0, "every corner of the floor slope lies in its chunk's box: %u outside", (unsigned)outside);
    check(missed == 0, "the floor slope is listed for every view that shows it: %u of %u missed", (unsigned)missed,
          (unsigned)shown);
    check(shown > 1000 && at_an_edge > 20 && under_the_floor > 200 && unlisted > 1000,
          "the views meet the frustum's edges and the floor's underside: %u shown, %u at an edge, %u under, %u unlisted",
          (unsigned)shown, (unsigned)at_an_edge, (unsigned)under_the_floor, (unsigned)unlisted);
}

/* A chain that loops, or leaves the pages, is walked no further than the live pages. */
static void walk_is_bounded(TerrainCull *cull)
{
    static TestWorld looped;
    world_init(&looped);
    const int32_t chunk[3] = { 0, 0, 1 };
    show(&looped, chunk, 2, false);
    show(&looped, (const int32_t[3]){ 1, 0, 1 }, 1, false);
    MorkTerrain terrain = terrain_of(&looped);
    check(terrain_cull_take(cull, &terrain), "a small view is taken");
    /* The sector's chain turns back on itself past its first page. */
    uint32_t first = looped.sectors[0].first;
    cull->next_live[cull->next_live[first]] = first;
    cull->sectors[0].pages = 1000;
    Camera camera = camera_at((const int32_t[3]){ 0, 0, 0 }, (const float[3]){ 4.0f, 4.0f, 0.0f }, 0.0f, 0.0f);
    terrain_cull_list(cull, &camera, 1.0f);
    check(cull->examined == looped.live_count, "a looped chain is walked for the %u live pages: %u",
          (unsigned)looped.live_count, (unsigned)cull->examined);
    cull->next_live[first] = PAGES + 7;
    cull->sectors[0].pages = 3;
    terrain_cull_list(cull, &camera, 1.0f);
    check(cull->examined == 1, "a chain ends at a link that is no page: %u examined", (unsigned)cull->examined);
}

void terrain_cull_checks(void)
{
    static TestWorld world;
    world_init(&world);
    hold_volume(&world);
    TerrainCull cull;
    if (!check(terrain_cull_init(&cull, PAGES, HELD_CHUNKS), "the cull has room")) {
        return;
    }
    MorkTerrain terrain = terrain_of(&world);
    check(terrain_cull_take(&cull, &terrain), "the volume of %u live pages in %u sectors is taken",
          (unsigned)world.live_count, (unsigned)world.sector_count);
    /* At a sector's corner, at the world's origin, where planes through the eye run along sector
       faces; and in a sector's middle. */
    turn_around(&world, &cull, "at a sector's corner", (const int32_t[3]){ 0, 0, 0 }, (const float[3]){ 0 }, 16);
    turn_around(&world, &cull, "in a sector's middle", (const int32_t[3]){ 2, 1, -2 },
                (const float[3]){ 0.0f, 7.75f, 0.5f }, 16);
    /* Stepping across chunk and sector borders, off every axis. */
    for (int step = 0; step <= 12; step++) {
        float along = -9.0f + 1.5f * (float)step;
        int32_t chunk[3];
        float offset[3];
        const float at[3] = { 4.0f * along - 3.3f, along + 0.6f, 2.0f * along + 0.05f };
        for (int axis = 0; axis < 3; axis++) {
            chunk[axis] = (int32_t)floorf(at[axis] / (float)MORK_CHUNK_EDGE_METRES);
            offset[axis] = at[axis] - (float)chunk[axis] * (float)MORK_CHUNK_EDGE_METRES;
        }
        char where[64];
        snprintf(where, sizeof where, "stepping, step %d", step);
        turn_around(&world, &cull, where, chunk, offset, 8);
    }
    sector_boxes_hold_their_chunks();
    cracked_chunks_are_listed_apart(&world, &cull);
    counts_are_checked(&world, &cull);
    behind_adds_nothing(&world, &cull);
    a_floor_slope_is_seen_at_a_frustum_s_and_a_sector_s_edge(&cull);
    walk_is_bounded(&cull);
    terrain_cull_shutdown(&cull);
}
