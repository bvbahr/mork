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

typedef struct FacetFace {
    /* Its quad's place in the pages, times the quads a page. */
    uint32_t quad;
    uint32_t corners[4];
    uint32_t facets[2];
    uint8_t face, level, made;
} FacetFace;

/* The words of a quad: its four corners' moves to where they are drawn (`packed`), with what its two triangles'
   facets are made of in their high bits, then two words for each triangle's facet (`packed_facet`). */
constexpr size_t MOVED_WORDS = 8;

/* Which ways the drawn facets of each run of quads face, so that the cull can leave out a run that faces
   away from the eye, as it does by the voxels' six facings without `facets`. A way is a direction and the
   sine of the farthest any facet counted to it lies from it. */
enum { FACET_WAYS = 32 };
typedef struct FacetWays {
    float way[FACET_WAYS][4];
    /* A bit a way for each run of each page; every bit where the run's facets are not known. */
    uint32_t *runs;
    /* Whether the run holds natural ground alone, which a shorter pixel stage draws. */
    bool *natural;
} FacetWays;

/* Moves the ground of `terrain`, whose blocks are made of what `made` says by kind, and writes the words
   of each quad the vertex stage reads into `moved`, and into `ways` where its runs face. False when there
   is no memory. */
bool facets_build(const MorkTerrain *terrain, const uint8_t *made, const LookTuneValues tune, uint32_t *moved,
                  FacetWays *ways);
/* The noise the coats and the tufts lie by, as common.glsl's `look_drift`, and the hash of a voxel. */
float facets_drift(float x, float y);
uint32_t facets_hash_at(int x, int y, int z);
void facets_shutdown(void);

/* The faces of the last build, and where the corner `k` of one is in voxels: on the mesh, and as drawn. */
const FacetFace *facets_faces(uint32_t *count);
const int32_t *facets_corner(const FacetFace *face, int k);
void facets_drawn(const FacetFace *face, int k, float out[3]);

#endif
