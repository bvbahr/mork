#include "look_facets.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { MOST_MEET = 4 };

typedef struct Corner {
    int32_t at[3];
    float p[3];
    float sum[3];
    float weight;
    /* Zero when the faces around it close. */
    uint32_t open;
    /* How many triangles about it are made of each. */
    uint8_t near[4];
    /* The facets that meet there, the first few, and how many. */
    uint32_t meet[MOST_MEET];
    uint8_t meets;
    uint8_t level;
    /* A built block's corner: neither moved nor pushed. */
    bool built;
} Corner;

typedef struct Facet {
    uint64_t key;
    float centre[3], normal[3];
    float area;
    float of[4];
    /* How level the ground lies there before the push, and its middle then. */
    float level;
    float rest[3];
    /* The same and the height, averaged over the land around. */
    float land, height;
    uint8_t made;
} Facet;

static struct {
    FacetFace *faces;
    uint32_t face_count, face_room;
    Corner *corners;
    uint32_t corner_count, corner_room;
    Facet *facets;
    uint32_t facet_count, facet_room;
    uint32_t *corner_slots, *facet_slots;
    uint32_t slots;
    LookTuneValues tune;
} ground;

static uint32_t hashed(uint32_t x)
{
    x ^= x >> 16;
    x *= 0x7feb352du;
    x ^= x >> 15;
    x *= 0x846ca68bu;
    return x ^ x >> 16;
}

uint32_t facets_hash_at(int x, int y, int z)
{
    return hashed((uint32_t)(x & 511) + 512u * (uint32_t)(z & 511) + 262144u * (uint32_t)(y & 4095));
}

static float unit(uint32_t h)
{
    return (float)(h & 0xffff) / 65535.0f;
}

/* The tetrahedron of its lattice cell that `f`, the place in the cell, lies in: the two steps on the way from
   the cell's low corner to its high one, and which of the six it is. */
static int tetra(const float f[3], int first[3], int second[3])
{
    static const int FIRST[6] = { 0, 0, 2, 1, 1, 2 }, NEXT[6] = { 1, 2, 0, 0, 2, 1 };
    int which = f[0] >= f[1] ? (f[1] >= f[2] ? 0 : f[0] >= f[2] ? 1 : 2) : (f[0] >= f[2] ? 3 : f[1] >= f[2] ? 4 : 5);
    for (int i = 0; i < 3; i++) {
        first[i] = i == FIRST[which];
        second[i] = first[i] || i == NEXT[which];
    }
    return which;
}

static void add_throw(const int c[3], float share, float out[3])
{
    uint32_t h = facets_hash_at(c[0], c[1], c[2]);
    float side = ground.tune[TUNE_push_side][0], up = ground.tune[TUNE_push_up][0];
    out[0] += share * ((float)(h & 1023) / 511.5f - 1) * side;
    out[1] += share * ((float)(h >> 10 & 1023) / 511.5f - 1) * up;
    out[2] += share * ((float)(h >> 20 & 1023) / 511.5f - 1) * side;
}

/* `p` with the push there: linear in each tetrahedron, so every facet of the ground stays flat, and of the
   place alone, so faces that share a corner stay joined. */
static void pushed(const float p[3], float out[3])
{
    int b[3], first[3], second[3], at[3];
    float f[3];
    for (int i = 0; i < 3; i++) {
        b[i] = (int)floorf(p[i] / 4);
        f[i] = p[i] / 4 - (float)b[i];
        out[i] = p[i];
    }
    tetra(f, first, second);
    float high = fmaxf(f[0], fmaxf(f[1], f[2])), low = fminf(f[0], fminf(f[1], f[2]));
    float mid = f[0] + f[1] + f[2] - high - low;
    const float shares[4] = { 1 - high, high - mid, mid - low, low };
    for (int n = 0; n < 4; n++) {
        for (int i = 0; i < 3; i++) {
            at[i] = 4 * (b[i] + (n == 1 ? first[i] : n == 2 ? second[i] : n == 3));
        }
        add_throw(at, shares[n], out);
    }
}

static bool room_for(void **items, uint32_t *room, uint32_t wanted, size_t size)
{
    if (wanted <= *room) {
        return true;
    }
    uint32_t next = wanted + wanted / 2 + 1024;
    void *grown = realloc(*items, next * size);
    if (grown == nullptr) {
        return false;
    }
    *items = grown;
    *room = next;
    return true;
}

static uint32_t corner_of(const int32_t at[3], uint8_t level)
{
    uint32_t slot = hashed((uint32_t)at[0] * 73856093u ^ (uint32_t)at[1] * 19349663u ^ (uint32_t)at[2] * 83492791u ^ level);
    for (;; slot++) {
        uint32_t *held = &ground.corner_slots[slot & (ground.slots - 1)];
        if (*held == 0) {
            Corner *corner = &ground.corners[ground.corner_count++];
            *corner = (Corner){ .at = { at[0], at[1], at[2] },
                                .p = { (float)at[0], (float)at[1], (float)at[2] }, .level = level };
            *held = ground.corner_count;
            return ground.corner_count - 1;
        }
        const Corner *corner = &ground.corners[*held - 1];
        if (memcmp(corner->at, at, sizeof corner->at) == 0 && corner->level == level) {
            return *held - 1;
        }
    }
}

static uint32_t facet_of(uint64_t key)
{
    uint32_t slot = hashed((uint32_t)key ^ hashed((uint32_t)(key >> 32)));
    for (;; slot++) {
        uint32_t *held = &ground.facet_slots[slot & (ground.slots - 1)];
        if (*held == 0) {
            ground.facets[ground.facet_count++] = (Facet){ .key = key };
            *held = ground.facet_count;
            return ground.facet_count - 1;
        }
        if (ground.facets[*held - 1].key == key) {
            return *held - 1;
        }
    }
}

/* The corners of the triangle `t` of a face: 0 1 2 or 0 2 3. */
static const int TRIANGLES[2][3] = { { 0, 1, 2 }, { 0, 2, 3 } };

static uint64_t facet_key(const FacetFace *face, int t)
{
    float f[3];
    int b[3], first[3], second[3];
    int axis = face->face >> 1;
    for (int i = 0; i < 3; i++) {
        float middle = 0;
        for (int n = 0; n < 3; n++) {
            middle += (float)ground.corners[face->corners[TRIANGLES[t][n]]].at[i] / 3;
        }
        middle -= i != axis ? 0 : face->face & 1 ? 0.015625f : -0.015625f;
        b[i] = (int)floorf(middle / 4);
        f[i] = middle / 4 - (float)b[i];
    }
    uint64_t which = (uint64_t)tetra(f, first, second);
    const uint64_t low = (1u << 18) - 1;
    return ((uint64_t)(b[0] + (1 << 17)) & low) | ((uint64_t)(b[1] + (1 << 17)) & low) << 18
         | ((uint64_t)(b[2] + (1 << 17)) & low) << 36 | which << 54 | (uint64_t)face->level << 57 | 1ull << 63;
}

/* Every quad of every live page as a face over welded corners. */
static bool weld(const MorkTerrain *terrain, const uint8_t *made)
{
    uint32_t most = 0;
    for (uint32_t s = 0; s < terrain->sector_count; s++) {
        uint32_t page = terrain->sectors[s].first;
        for (uint32_t n = 0; n < terrain->sectors[s].pages; n++, page = terrain->next_live[page]) {
            most += (uint32_t)terrain->page_headers[page * 4 + 3] & ((1u << MORK_PAGE_COUNT_BITS) - 1);
        }
    }
    uint32_t slots = 1024;
    while (slots < most * 4) {
        slots *= 2;
    }
    if (!room_for((void **)&ground.faces, &ground.face_room, most, sizeof *ground.faces)
        || !room_for((void **)&ground.corners, &ground.corner_room, most * 3, sizeof *ground.corners)
        || !room_for((void **)&ground.facets, &ground.facet_room, most * 2, sizeof *ground.facets)) {
        return false;
    }
    if (slots > ground.slots) {
        free(ground.corner_slots);
        free(ground.facet_slots);
        ground.corner_slots = malloc(slots * sizeof *ground.corner_slots);
        ground.facet_slots = malloc(slots * sizeof *ground.facet_slots);
        ground.slots = ground.corner_slots == nullptr || ground.facet_slots == nullptr ? 0 : slots;
        if (ground.slots == 0) {
            return false;
        }
    }
    memset(ground.corner_slots, 0, ground.slots * sizeof *ground.corner_slots);
    memset(ground.facet_slots, 0, ground.slots * sizeof *ground.facet_slots);
    ground.face_count = ground.corner_count = ground.facet_count = 0;
    for (uint32_t s = 0; s < terrain->sector_count; s++) {
        uint32_t page = terrain->sectors[s].first;
        for (uint32_t n = 0; n < terrain->sectors[s].pages; n++, page = terrain->next_live[page]) {
            const int32_t *header = &terrain->page_headers[(size_t)page * 4];
            uint32_t count = (uint32_t)header[3] & ((1u << MORK_PAGE_COUNT_BITS) - 1);
            for (uint32_t q = 0; q < count; q++) {
                uint32_t quad = page * MORK_PAGE_QUADS + q;
                const uint32_t *words = &terrain->pages[(size_t)quad * MORK_QUAD_WORDS];
                if (words[0] >> 26 & 1 || ground.corner_count + 4 > ground.corner_room) {
                    continue;
                }
                FacetFace *face = &ground.faces[ground.face_count++];
                *face = (FacetFace){ .quad = quad, .face = (uint8_t)(words[0] >> 15 & 7),
                                     .level = (uint8_t)(words[1] >> 24), .made = made[words[1] & 0xffff] };
                int axis = face->face >> 1;
                for (int k = 0; k < 4; k++) {
                    int32_t at[3];
                    for (int i = 0; i < 3; i++) {
                        at[i] = header[i] * MORK_CHUNK_EDGE_VOXELS + (int32_t)(words[0] >> (5 * i) & 31);
                    }
                    at[(axis + 1) % 3] += k == 1 || k == 2 ? (int32_t)(words[0] >> 18 & 15) + 1 : 0;
                    at[(axis + 2) % 3] += k >= 2 ? (int32_t)(words[0] >> 22 & 15) + 1 : 0;
                    face->corners[k] = corner_of(at, face->level);
                }
                for (int k = 0; k < 4; k++) {
                    Corner *corner = &ground.corners[face->corners[k]];
                    corner->built = corner->built || face->made == FACET_BUILT;
                    uint32_t next = hashed(face->corners[(k + 1) & 3] + 1), before = hashed(face->corners[(k + 3) & 3] + 1);
                    corner->open += face->face & 1 ? next - before : before - next;
                }
                if (face->made != FACET_BUILT) {
                    face->facets[0] = facet_of(facet_key(face, 0));
                    face->facets[1] = facet_of(facet_key(face, 1));
                }
            }
        }
    }
    return true;
}

/* Moves each corner free to move by `share` of the way to the mean of what was summed for it, and no
   farther from its place on the mesh than the sim's own surface would lie from the drawn one. */
static void move_by(float share)
{
    for (uint32_t c = 0; c < ground.corner_count; c++) {
        Corner *corner = &ground.corners[c];
        if (corner->weight > 0 && !corner->built && corner->open == 0) {
            float most = 1.5f * (float)(1 << corner->level);
            for (int i = 0; i < 3; i++) {
                float p = corner->p[i] + share * (corner->sum[i] / corner->weight - corner->p[i]);
                corner->p[i] = fminf(fmaxf(p, (float)corner->at[i] - most), (float)corner->at[i] + most);
            }
        }
        corner->weight = corner->sum[0] = corner->sum[1] = corner->sum[2] = 0;
    }
}

static void smooth(void)
{
    for (uint32_t f = 0; f < ground.face_count; f++) {
        const FacetFace *face = &ground.faces[f];
        for (int k = 0; k < 4; k++) {
            Corner *corner = &ground.corners[face->corners[k]];
            for (int side = 1; side < 4; side += 2) {
                const float *p = ground.corners[face->corners[(k + side) & 3]].p;
                for (int i = 0; i < 3; i++) {
                    corner->sum[i] += p[i];
                }
                corner->weight += 1;
            }
        }
    }
    move_by(0.6f);
}

/* The triangle's normal, as long as twice its area, out of the ground. */
static void normal_of(const FacetFace *face, const float *const p[3], float out[3])
{
    float a[3], b[3], turn = face->face & 1 ? 1 : -1;
    for (int i = 0; i < 3; i++) {
        a[i] = p[1][i] - p[0][i];
        b[i] = p[2][i] - p[0][i];
    }
    out[0] = turn * (a[1] * b[2] - a[2] * b[1]);
    out[1] = turn * (a[2] * b[0] - a[0] * b[2]);
    out[2] = turn * (a[0] * b[1] - a[1] * b[0]);
}

/* Each facet's plane from its triangles as they lie, pushed or not. */
static void take_planes(bool as_pushed)
{
    for (uint32_t f = 0; f < ground.facet_count; f++) {
        Facet *facet = &ground.facets[f];
        *facet = (Facet){ .key = facet->key, .level = facet->normal[1],
                          .rest = { facet->centre[0], facet->centre[1], facet->centre[2] } };
    }
    for (uint32_t f = 0; f < ground.face_count; f++) {
        const FacetFace *face = &ground.faces[f];
        for (int t = 0; t < 2 && face->made != FACET_BUILT; t++) {
            Facet *facet = &ground.facets[face->facets[t]];
            float at[3][3], normal[3];
            for (int n = 0; n < 3; n++) {
                const Corner *corner = &ground.corners[face->corners[TRIANGLES[t][n]]];
                memcpy(at[n], corner->p, sizeof at[n]);
                if (as_pushed && !corner->built) {
                    pushed(corner->p, at[n]);
                }
            }
            normal_of(face, (const float *const[3]){ at[0], at[1], at[2] }, normal);
            float area = sqrtf(normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]) + 1e-6f;
            for (int i = 0; i < 3; i++) {
                facet->normal[i] += normal[i];
                facet->centre[i] += area * (at[0][i] + at[1][i] + at[2][i]) / 3;
            }
            facet->area += area;
            facet->of[face->made] += area;
        }
    }
    for (uint32_t f = 0; f < ground.facet_count; f++) {
        Facet *facet = &ground.facets[f];
        float length = sqrtf(facet->normal[0] * facet->normal[0] + facet->normal[1] * facet->normal[1]
                             + facet->normal[2] * facet->normal[2]);
        for (int i = 0; i < 3; i++) {
            facet->centre[i] /= fmaxf(facet->area, 1e-6f);
            facet->normal[i] = length > 1e-5f ? facet->normal[i] / length : 0;
        }
    }
}

/* Draws every corner toward the planes of the facets around it: inside a facet onto its plane, between two
   onto the line they meet in. */
static void flatten(void)
{
    take_planes(false);
    for (uint32_t f = 0; f < ground.face_count; f++) {
        const FacetFace *face = &ground.faces[f];
        for (int t = 0; t < 2 && face->made != FACET_BUILT; t++) {
            const Facet *facet = &ground.facets[face->facets[t]];
            for (int n = 0; n < 3; n++) {
                Corner *corner = &ground.corners[face->corners[TRIANGLES[t][n]]];
                float off = 0;
                for (int i = 0; i < 3; i++) {
                    off += (corner->p[i] - facet->centre[i]) * facet->normal[i];
                }
                for (int i = 0; i < 3; i++) {
                    corner->sum[i] += corner->p[i] - off * facet->normal[i];
                }
                corner->weight += 1;
            }
        }
    }
    move_by(1);
}

/* The facets that meet at each corner. */
static void meet_facets(void)
{
    for (uint32_t f = 0; f < ground.face_count; f++) {
        const FacetFace *face = &ground.faces[f];
        for (int t = 0; t < 2 && face->made != FACET_BUILT; t++) {
            for (int n = 0; n < 3; n++) {
                Corner *corner = &ground.corners[face->corners[TRIANGLES[t][n]]];
                int m = 0;
                while (m < corner->meets && corner->meet[m] != face->facets[t]) {
                    m++;
                }
                if (m == corner->meets && m < MOST_MEET) {
                    corner->meet[corner->meets++] = face->facets[t];
                }
            }
        }
    }
}

/* Whether two facets meet all along the edge between two corners. */
static bool on_border(const Corner *a, const Corner *b)
{
    int shared = 0;
    for (int m = 0; m < a->meets; m++) {
        for (int n = 0; n < b->meets; n++) {
            shared += a->meet[m] == b->meet[n];
        }
    }
    return shared >= 2;
}

/* Draws the corners along each border of two facets toward one line between its ends, where more facets
   meet, and those inside a facet after them: the voxels' steps would leave a border a saw's edge wherever
   the two lie nearly in one plane. */
static void straighten(void)
{
    static const int EDGES[5][2] = { { 0, 1 }, { 1, 2 }, { 2, 3 }, { 3, 0 }, { 0, 2 } };
    for (uint32_t f = 0; f < ground.face_count; f++) {
        const FacetFace *face = &ground.faces[f];
        for (int e = 0; e < 5 && face->made != FACET_BUILT; e++) {
            Corner *a = &ground.corners[face->corners[EDGES[e][0]]], *b = &ground.corners[face->corners[EDGES[e][1]]];
            bool border = on_border(a, b);
            for (int way = 0; way < 2; way++) {
                Corner *to = way == 0 ? a : b;
                const Corner *from = way == 0 ? b : a;
                if (to->meets < 2 || (to->meets == 2 && border)) {
                    for (int i = 0; i < 3; i++) {
                        to->sum[i] += from->p[i];
                    }
                    to->weight += 1;
                }
            }
        }
    }
    move_by(0.6f);
}

float facets_drift(float x, float y)
{
    int bx = (int)floorf(x), by = (int)floorf(y);
    float fx = x - (float)bx, fy = y - (float)by, v[4];
    fx = fx * fx * (3 - 2 * fx);
    fy = fy * fy * (3 - 2 * fy);
    for (int i = 0; i < 4; i++) {
        v[i] = unit(hashed((uint32_t)((bx + (i & 1)) & 63) + 64 * (uint32_t)((by + (i >> 1)) & 63) + 77));
    }
    return (v[0] * (1 - fx) + v[1] * fx) * (1 - fy) + (v[2] * (1 - fx) + v[3] * fx) * fy;
}

/* The lie of the land about each facet: its level and its height, averaged with those of the facets it
   shares a corner with, `rounds` times over, each reaching a facet farther. */
static void take_land(int rounds)
{
    for (uint32_t f = 0; f < ground.facet_count; f++) {
        Facet *facet = &ground.facets[f];
        facet->land = facet->level;
        facet->height = facet->centre[1];
    }
    for (int round = 0; round < rounds; round++) {
        for (uint32_t f = 0; f < ground.face_count; f++) {
            const FacetFace *face = &ground.faces[f];
            for (int t = 0; t < 2 && face->made != FACET_BUILT; t++) {
                const Facet *facet = &ground.facets[face->facets[t]];
                for (int n = 0; n < 3; n++) {
                    Corner *corner = &ground.corners[face->corners[TRIANGLES[t][n]]];
                    corner->sum[0] += facet->land;
                    corner->sum[1] += facet->height;
                    corner->weight += 1;
                }
            }
        }
        for (uint32_t f = 0; f < ground.facet_count; f++) {
            ground.facets[f].land = ground.facets[f].height = ground.facets[f].area = 0;
        }
        for (uint32_t f = 0; f < ground.face_count; f++) {
            const FacetFace *face = &ground.faces[f];
            for (int t = 0; t < 2 && face->made != FACET_BUILT; t++) {
                Facet *facet = &ground.facets[face->facets[t]];
                for (int n = 0; n < 3; n++) {
                    const Corner *corner = &ground.corners[face->corners[TRIANGLES[t][n]]];
                    facet->land += corner->sum[0] / corner->weight;
                    facet->height += corner->sum[1] / corner->weight;
                    facet->area += 1;
                }
            }
        }
        for (uint32_t f = 0; f < ground.facet_count; f++) {
            ground.facets[f].land /= fmaxf(ground.facets[f].area, 1);
            ground.facets[f].height /= fmaxf(ground.facets[f].area, 1);
        }
        for (uint32_t c = 0; c < ground.corner_count; c++) {
            Corner *corner = &ground.corners[c];
            corner->weight = corner->sum[0] = corner->sum[1] = 0;
        }
    }
}

/* What each facet is made of. The land decides more than the facet: turf where it lies level, rock where it
   is steep and on crests, and earth between them; the broad noise moves the borders and lays level ground
   bare here and there. */
static void make_facets(void)
{
    take_planes(false);
    take_planes(true);
    take_land((int)ground.tune[TUNE_land][0]);
    for (uint32_t f = 0; f < ground.facet_count; f++) {
        Facet *facet = &ground.facets[f];
        float own = unit(hashed((uint32_t)facet->key ^ hashed((uint32_t)(facet->key >> 32)))) - 0.5f;
        float x = facet->centre[0], z = facet->centre[2];
        float broad = 0.75f * facets_drift(x / 60 + ground.tune[TUNE_patch_at][0], z / 60 + 4) + 0.25f * facets_drift(x / 21, z / 21 + 31);
        float crest = facet->centre[1] - facet->height;
        float level = 0.75f * facet->land + 0.25f * facet->level - ground.tune[TUNE_crest][0] * fmaxf(crest, 0)
                    + 0.16f * (broad - 0.5f) + 0.02f * own;
        int most = facet->of[1] > facet->of[0] ? 1 : 0;
        most = facet->of[2] > facet->of[most] ? 2 : most;
        if (most == FACET_ROCK) {
            facet->made = level > 0.84f && broad > 0.55f ? FACET_EARTH : level > 0.88f && broad < 0.36f ? FACET_DUST : FACET_ROCK;
        } else if (level < ground.tune[TUNE_earth_level][0]) {
            facet->made = FACET_ROCK;
        } else if (facet->of[0] * 2 > facet->of[1] && level > ground.tune[TUNE_turf_level][0] && broad > ground.tune[TUNE_bare][0]) {
            facet->made = FACET_TURF;
        } else {
            facet->made = FACET_EARTH;
        }
    }
}

/* Gives each facet what most of those around it are made of, itself among them, so that no facet
   stands alone in another coat. */
static void settle_facets(void)
{
    for (uint32_t c = 0; c < ground.corner_count; c++) {
        memset(ground.corners[c].near, 0, sizeof ground.corners[c].near);
    }
    for (uint32_t f = 0; f < ground.facet_count; f++) {
        memset(ground.facets[f].of, 0, sizeof ground.facets[f].of);
    }
    for (int gather = 0; gather < 2; gather++) {
        for (uint32_t f = 0; f < ground.face_count; f++) {
            const FacetFace *face = &ground.faces[f];
            for (int t = 0; t < 2 && face->made != FACET_BUILT; t++) {
                Facet *facet = &ground.facets[face->facets[t]];
                for (int n = 0; n < 3; n++) {
                    Corner *corner = &ground.corners[face->corners[TRIANGLES[t][n]]];
                    if (gather == 0) {
                        corner->near[facet->made]++;
                        continue;
                    }
                    for (int m = 0; m < 4; m++) {
                        facet->of[m] += (float)corner->near[m];
                    }
                }
            }
        }
    }
    for (uint32_t f = 0; f < ground.facet_count; f++) {
        Facet *facet = &ground.facets[f];
        int most = facet->made;
        for (int m = 0; m < 4; m++) {
            most = facet->of[m] > facet->of[most] ? m : most;
        }
        facet->made = (uint8_t)most;
    }
}

/* A corner's move from the mesh to where it is drawn: 10 bits an axis, signed, in 128ths of its cell. */
static uint32_t packed(const Corner *corner)
{
    uint32_t word = corner->built ? 1u << 30 : 0;
    float scale = 128.0f / (float)(1 << corner->level), drawn[3];
    memcpy(drawn, corner->p, sizeof drawn);
    if (!corner->built) {
        pushed(corner->p, drawn);
    }
    for (int i = 0; i < 3; i++) {
        long moved = lroundf((drawn[i] - (float)corner->at[i]) * scale);
        moved = moved < -511 ? -511 : moved > 511 ? 511 : moved;
        word |= ((uint32_t)moved & 1023) << (10 * i);
    }
    return word;
}

/* A direction in 16 bits: its octahedron's two axes, 8 bits each. */
static uint32_t packed_normal(const float n[3])
{
    float sum = fabsf(n[0]) + fabsf(n[1]) + fabsf(n[2]);
    if (sum < 1e-5f) {
        return 127 | 127u << 8;
    }
    float a = n[0] / sum, b = n[2] / sum;
    if (n[1] < 0) {
        float folded = (1 - fabsf(b)) * (a < 0 ? -1.0f : 1.0f);
        b = (1 - fabsf(a)) * (b < 0 ? -1.0f : 1.0f);
        a = folded;
    }
    return (uint32_t)lroundf((a + 1) * 127) | (uint32_t)lroundf((b + 1) * 127) << 8;
}

/* Which of its coat's three tones a facet takes where the noise is `pick`. */
static uint32_t tone_of(int made, float pick)
{
    float full = made == FACET_TURF ? ground.tune[TUNE_dry_from][0] : made == FACET_EARTH ? 0.55f : 0.60f;
    float half = made == FACET_TURF ? full - 0.14f : made == FACET_EARTH ? 0.42f : 0.45f;
    return pick > full ? 2 : pick > half ? 1 : 0;
}

/* A facet as the vertex stage reads it, for a quad of the chunk whose low corner is `base`: in the first word
   its normal (16 bits), its middle's x and z from 8 voxels before the chunk (5 bits each), what it is made of
   (2 bits) and its tone near by and far off (2 bits each); in the second its own shifts of value and hue (8
   bits each) and the ground's height at that middle before the push, in 32nds from 32 voxels below the chunk
   (12 bits). */
static void packed_facet(const Facet *facet, const int32_t base[3], uint32_t out[2])
{
    int b[3], first[3], second[3], middle[3];
    /* The place in the lattice cell of a point in each of its six tetrahedra. */
    static const float WITHIN[6][3] = { { .8f, .5f, .2f }, { .8f, .2f, .5f }, { .5f, .2f, .8f },
                                        { .5f, .8f, .2f }, { .2f, .8f, .5f }, { .2f, .5f, .8f } };
    int which = tetra(WITHIN[facet->key >> 54 & 7], first, second);
    for (int i = 0; i < 3; i++) {
        b[i] = (int)(facet->key >> (18 * i) & ((1u << 18) - 1)) - (1 << 17);
        middle[i] = 4 * b[i] + first[i] + second[i] + 1;
    }
    /* The noise and the hashes go round the ground map's side. */
    float x = (float)(4 * (b[0] & 127) + middle[0] - 4 * b[0]), z = (float)(4 * (b[2] & 127) + middle[2] - 4 * b[2]);
    float y = (float)middle[1];
    uint32_t h = hashed(facets_hash_at(4 * b[0], 4 * b[1], 4 * b[2]) + (uint32_t)which * 7919u);
    /* Rock lies in broader beds than turf. */
    float broad = facet->made == FACET_ROCK ? facets_drift(x / 46 + y / 26, z / 46 + y / 26)
                                            : facets_drift(x / 26 + y / 40, z / 26 + y / 40);
    float own = unit(hashed(h + 11));
    float fall = -(((float)middle[0] - facet->rest[0]) * facet->normal[0] + ((float)middle[2] - facet->rest[2]) * facet->normal[2])
               / fmaxf(facet->normal[1], 0.25f);
    float height = facet->rest[1] + fminf(fmaxf(fall, -3), 3) - (float)base[1] + 32;
    out[0] = packed_normal(facet->normal) | (uint32_t)((middle[0] - base[0] + 8) & 31) << 16
           | (uint32_t)((middle[2] - base[2] + 8) & 31) << 21 | (uint32_t)facet->made << 26
           | tone_of(facet->made, broad + 0.22f * (own - broad)) << 28 | tone_of(facet->made, broad + 0.08f * (own - broad)) << 30;
    out[1] = (uint32_t)lroundf(unit(h) * 255) | (uint32_t)lroundf(unit(hashed(h + 5)) * 255) << 8
           | (uint32_t)lroundf(fminf(fmaxf(height, 0), 127) * 32) << 16;
}

/* Counts a facet along `n` to the way nearest it, for the run of quads it is drawn in. */
static void face_way(FacetWays *ways, uint32_t run, const float n[3])
{
    if (n[0] == 0 && n[1] == 0 && n[2] == 0) {
        return;
    }
    int nearest = 0;
    float most = -2;
    for (int w = 0; w < FACET_WAYS; w++) {
        const float *way = ways->way[w];
        float along = way[0] * n[0] + way[1] * n[1] + way[2] * n[2];
        nearest = along > most ? w : nearest;
        most = fmaxf(most, along);
    }
    ways->runs[run] |= 1u << nearest;
    ways->way[nearest][3] = fmaxf(ways->way[nearest][3], sqrtf(fmaxf(1 - most * most, 0)));
}

/* The ways, evenly over the sphere on a spiral, and no run facing any yet. */
static void begin_ways(FacetWays *ways, uint32_t runs)
{
    memset(ways->runs, 0, runs * sizeof *ways->runs);
    memset(ways->natural, true, runs * sizeof *ways->natural);
    for (int w = 0; w < FACET_WAYS; w++) {
        float y = 1 - (2 * (float)w + 1) / FACET_WAYS, turn = 2.3999632f * (float)w, wide = sqrtf(1 - y * y);
        ways->way[w][0] = wide * cosf(turn);
        ways->way[w][1] = y;
        ways->way[w][2] = wide * sinf(turn);
        ways->way[w][3] = 0;
    }
}

bool facets_build(const MorkTerrain *terrain, const uint8_t *made, const LookTuneValues tune, uint32_t *moved,
                  FacetWays *ways)
{
    memcpy(ground.tune, tune, sizeof ground.tune);
    if (!weld(terrain, made)) {
        return false;
    }
    for (int round = 0; round < (int)tune[TUNE_smooth][0]; round++) {
        smooth();
    }
    meet_facets();
    for (int round = 0; round < (int)tune[TUNE_flatten][0]; round++) {
        straighten();
        flatten();
    }
    make_facets();
    for (int round = 0; round < 5; round++) {
        settle_facets();
    }
    begin_ways(ways, terrain->page_count * (MORK_PAGE_QUADS / MORK_RUN_QUADS));
    for (uint32_t f = 0; f < ground.face_count; f++) {
        const FacetFace *face = &ground.faces[f];
        uint32_t *words = &moved[(size_t)face->quad * MOVED_WORDS];
        uint32_t run = face->quad / MORK_RUN_QUADS;
        for (int k = 0; k < 4; k++) {
            words[k] = packed(&ground.corners[face->corners[k]]);
            if (face->made != FACET_BUILT) {
                words[k] |= (uint32_t)(ground.facets[face->facets[k / 2]].made >> (k & 1) & 1) << 31;
            }
        }
        memset(&words[4], 0, 4 * sizeof *words);
        if (face->made == FACET_BUILT) {
            ways->natural[run] = false;
            float n[3] = {};
            n[face->face >> 1] = face->face & 1 ? 1 : -1;
            face_way(ways, run, n);
            continue;
        }
        const int32_t *chunk = &terrain->page_headers[(size_t)(face->quad / MORK_PAGE_QUADS) * 4];
        const int32_t base[3] = { chunk[0] * MORK_CHUNK_EDGE_VOXELS, chunk[1] * MORK_CHUNK_EDGE_VOXELS,
                                  chunk[2] * MORK_CHUNK_EDGE_VOXELS };
        for (int t = 0; t < 2; t++) {
            const Facet *facet = &ground.facets[face->facets[t]];
            packed_facet(facet, base, &words[4 + 2 * t]);
            face_way(ways, run, facet->normal);
        }
    }
    return true;
}

void facets_shutdown(void)
{
    free(ground.faces);
    free(ground.corners);
    free(ground.facets);
    free(ground.corner_slots);
    free(ground.facet_slots);
}

const FacetFace *facets_faces(uint32_t *count)
{
    *count = ground.face_count;
    return ground.faces;
}

const int32_t *facets_corner(const FacetFace *face, int k)
{
    return ground.corners[face->corners[k]].at;
}

void facets_drawn(const FacetFace *face, int k, float out[3])
{
    const Corner *corner = &ground.corners[face->corners[k]];
    memcpy(out, corner->p, sizeof corner->p);
    if (!corner->built) {
        pushed(corner->p, out);
    }
}
