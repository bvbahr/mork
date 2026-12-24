#ifndef MORK_CLIENT_LOOK_FACETS_H
#define MORK_CLIENT_LOOK_FACETS_H

/* The look study's faceted ground: every natural corner of the mesh is moved so that the ground lies in flat
   facets, one to a tetrahedron of a lattice of 4 voxels, and each facet is told what it is made of. The
   push that tilts the facets is the lattice's (`pushed`). All that never changes of a corner and of a facet is
   worked out here, once, and packed small: the vertex stage only unpacks it.

   Faked: the whole mesh is welded and moved here, on the client's main thread, once its pages settle; a
   real one would be moved in the core as a chunk is meshed. */

#include <stddef.h>
#include <stdint.h>

#include "look_tune.h"
#include "mork_core.h"

enum { FACET_TURF, FACET_EARTH, FACET_ROCK, FACET_DUST, FACET_BUILT };
/* What a kind of block is made of where it is a road's tread (task/map-walk): FACET_ROAD + its road, asphalt,
   gravel and dirt in turn. A facet of a road is drawn in the road's one colour. */
enum { FACET_ROAD = 5, FACET_ROADS = 3 };

typedef struct FacetFace {
    /* Its quad's place in the pages, times the quads a page, and the place it is drawn from, among those of its
       chunk (`FacetRuns`). */
    uint32_t quad, slot;
    uint32_t corners[4];
    uint32_t facets[2];
    uint8_t face, level, made;
    /* 0, or 1 and the road whose tread it is. */
    uint8_t road;
} FacetFace;

/* The words of a quad: where its four corners are drawn (`placed`), and two for the facet of each of its two
   triangles (`packed_facet`), corners and triangles in the order they are drawn in. Every quad's places come
   before the first one's facets, so that ground no light reaches reads nothing else. */
constexpr size_t PLACE_WORDS = 4;
constexpr size_t FACET_WORDS = 4;
constexpr size_t MOVED_WORDS = PLACE_WORDS + FACET_WORDS;

/* What the cull reads of a run of quads, in place of the voxels' six facings: the mesh's order puts a slope's
   treads in one run and its risers in another, each with facets of every lean, so a chunk's quads are drawn in
   an order of their own, by what their facets face. */
typedef struct FacetRun {
    /* The middle of what its facets face, and the cosine and the sine of the farthest any of them leans from it. */
    float axis[3], leans_cos, leans_sin;
    /* The least any of its corners lies along its facet's normal, from the chunk's low corner in metres: the
       facet is seen only from farther along it. */
    float depth;
    /* Whether the rest is known: it is not from when its page changes to when the ground is built anew. */
    bool known;
    /* Whether it holds natural ground alone, which a shorter pixel stage draws. */
    bool natural;
    /* And whether one light lies on all of it, bar what is carried by, which a shorter one still draws: the open
       sky's, or none, as in the caves. */
    bool even, dark;
} FacetRun;
/* The box round what a chunk draws, from its low corner in metres. */
typedef struct FacetBox {
    float low[3], high[3];
} FacetBox;
typedef struct FacetRuns {
    /* By run of each page, and by page: every page of a chunk has the chunk's box. */
    FacetRun *runs;
    FacetBox *boxes;
} FacetRuns;
/* Forgets the page `page`, which has changed: its runs are drawn as the mesh has them, and never left out. */
void facets_forget(FacetRuns *runs, uint32_t page);

/* Moves the ground of `terrain`, whose blocks are made of what `made` says by kind. Writes its pages into
   `pages` with each chunk's quads in the order they are drawn in, the words of each quad the vertex stage reads
   into `moved` in the same order, and what the cull reads into `runs`. False when there is no memory. */
bool facets_build(const MorkTerrain *terrain, const uint8_t *made, const LookTuneValues tune, uint32_t *pages,
                  uint32_t *moved, FacetRuns *runs);
/* The noise the coats and the tufts lie by, as common.glsl's `look_drift`, and the hash of a voxel. */
float facets_drift(float x, float y);
uint32_t facets_hash_at(int x, int y, int z);
void facets_shutdown(void);

/* The faces of the last build, and where the corner `k` of one is in voxels: on the mesh, and as drawn. */
const FacetFace *facets_faces(uint32_t *count);
/* How far each corner of a face is moved from the mesh, 10 bits an axis, signed, in 128ths of its cell, with what
   its two triangles' facets are made of in the high bits. */
void facets_moves(const FacetFace *face, uint32_t out[4]);
const int32_t *facets_corner(const FacetFace *face, int k);
void facets_drawn(const FacetFace *face, int k, float out[3]);

#endif
