#ifndef MORK_CLIENT_LOOK_FACETS_H
#define MORK_CLIENT_LOOK_FACETS_H

/* The look study's faceted ground: every natural corner of the mesh is moved so that the ground lies in flat
   facets, one to a tetrahedron of a lattice of 4 voxels, and each facet is told what it is made of. The
   push that tilts the facets is the vertex stage's (client/look/common.glsl), which this mirrors.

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

/* The words of a quad: its corners' moves, with what its two facets are made of in their high bits, and the
   two facets' normals. */
constexpr size_t MOVED_WORDS = 5;

/* Moves the ground of `terrain`, whose blocks are made of what `made` says by kind, and writes the words
   of each quad the vertex stage reads into `moved`. False when there is no memory. */
bool facets_build(const MorkTerrain *terrain, const uint8_t *made, const LookTuneValues tune, uint32_t *moved);
void facets_shutdown(void);

/* The faces of the last build, and where the corner `k` of one is in voxels: on the mesh, and as drawn. */
const FacetFace *facets_faces(uint32_t *count);
const int32_t *facets_corner(const FacetFace *face, int k);
void facets_drawn(const FacetFace *face, int k, float out[3]);

#endif
