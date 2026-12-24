#ifndef MORK_CLIENT_ACTORS_CULL_H
#define MORK_CLIENT_ACTORS_CULL_H

#include <stddef.h>
#include <stdint.h>

#include "camera.h"
#include "mork_core.h"

/* Which actors the view may see, so that the others' vertices are never submitted. An actor's box is
   made from its pose: each bone's vertices lie in a sphere in the mesh, which its bone's transform, the
   actor's yaw and its feet carry to where the vertex stage draws them. The box holds every vertex drawn,
   so leaving out the actors whose box the frustum misses leaves the picture as it was. Actors cast no
   shadows (D-ZS43UVPNS5JBWJAV) and their carried lights belong to the slots, not the figures
   (D-KVS3DS6QHWFJRKUP). Plain arithmetic that calls nothing of the core. */

/* A sphere in the mesh's frame that holds a bone's vertices at every level; a negative radius for a bone
   with none. */
typedef struct ActorSphere {
    float centre[3];
    float radius;
} ActorSphere;

/* What the vertex stage takes of each instance beside its placement: the sky light and the block light its
   body stands in, its row of the palette, and the beams whose walk its fragments skip, a bit a light slot, those
   at or above `above`, relative to the eye. */
typedef struct ActorInstance {
    float sky;
    float block;
    uint32_t row;
    uint32_t proven;
    float above;
    /* A trial: the beams with a record in the shade buffer, a bit a light slot, and the word they start at. */
    uint32_t shaded;
    uint32_t first;
} ActorInstance;

/* A trial: the bone middles kept a figure, and the most words one beam's record takes. */
constexpr uint32_t ACTOR_MIDDLES = 64;
constexpr uint32_t ACTOR_SHADE_WORDS = 8;

/* Writes into `out`, ACTOR_MIDDLES long, the middle of each bone's sphere as `palette_row` and `placement` pose it,
   relative to the eye; not a number for a bone with no vertex and past the kind's `bones`. */
void actors_cull_bone_middles(const ActorSphere spheres[], uint32_t bones, const float palette_row[],
                              const MorkPlacement *placement, float (*out)[3]);

/* Writes into `out` the sphere of each of a kind's `bones`, from the vertices of its `levels` meshes,
   `meshes[level]` holding `counts[level]`. Every vertex's bone is below `bones`. */
void actors_cull_bone_spheres(const MorkActorVertex *const meshes[], const uint32_t counts[], uint32_t levels,
                              uint32_t bones, ActorSphere out[]);

/* The box, relative to the eye, of an actor at `placement` posed by its palette row, a row-major 3x4 transform a bone
   (MORK_FLOATS_PER_BONE), of a kind with the `bones` spheres. */
MorkBounds actors_cull_box(const ActorSphere spheres[], uint32_t bones, const float palette_row[],
                         const MorkPlacement *placement);

/* Of the rows `first` to `first + rows`, appends those whose box `frustum` may see to `placements` and
   `instances` from `at`, in their order, and returns how many. */
uint32_t actors_cull_compact(const Frustum *frustum, const MorkBounds boxes[], const MorkPlacement row_placements[],
                             const ActorInstance row_instances[], uint32_t first, uint32_t rows,
                             MorkPlacement placements[], ActorInstance instances[], uint32_t at);

/* Sets `row_submitted` to 1 for the row of each instance in `range` of `seen_instances`, a range as the draw reads
   it, so that what the draw leaves out stays 0. */
void actors_cull_mark_submitted(uint32_t row_submitted[], const ActorInstance seen_instances[], MorkKindRange range);

/* Of the rows `first` to `first + rows`, how many stand with their feet on the picture that `view_projection` draws
   (column-major, as GL takes it, of points relative to the eye) and have 0 in `row_submitted`. A body holds its feet,
   so a right cull submits each of them. It reads the matrix the actors are drawn with and where their feet are, and
   neither the planes nor the boxes the cull judges by. */
uint32_t actors_cull_left_out(const float view_projection[16], const MorkPlacement row_placements[],
                              const uint32_t row_submitted[], uint32_t first, uint32_t rows);

/* What the renderer keeps of the actors in the client's own memory: each kind's spheres, and for each slot of the
   session's table the arrays the upload and the cull fill. One block, whose layout is the one statement of its size:
   what a plan of a session counts (actors_store_slot_bytes, actors_store_kinds_bytes) and what actors_store_make
   allocates. The GPU's copies are not in it. */
typedef struct ActorsStore {
    /* Null while nothing is held. */
    void *block;
    size_t bytes;
    /* What the block was laid for: the table's slots, and each kind's bones. */
    uint32_t slots;
    uint32_t kinds;
    uint32_t bones[MORK_MAX_ACTOR_KINDS];
    /* Each kind's spheres, a bone each, what its actors' boxes are made from. */
    ActorSphere *spheres[MORK_MAX_ACTOR_KINDS];
    /* Each row's box, placement and instance as last uploaded, which each frame's cull reads. */
    MorkBounds *boxes;
    MorkPlacement *row_placements;
    ActorInstance *row_instances;
    /* For each row, whether the last cull submitted it. */
    uint32_t *row_submitted;
    /* The frame's visible actors, as they are written to the buffers. */
    MorkPlacement *seen_placements;
    ActorInstance *seen_instances;
    /* Of those, the figures the core judges the beams' walks to, and what it says: the beams proved clear, and
       from what height. */
    MorkBounds *seen_bounds;
    uint32_t *seen_proven;
    float *seen_above;
    /* A trial: each row's bone middles and the seen ones', what the core says of each, and its records. */
    float (*row_middles)[3];
    float (*seen_middles)[3];
    uint32_t *seen_shaded;
    uint32_t *seen_first;
    uint32_t *shade_words;
} ActorsStore;

/* What each slot of the table adds to a store. */
size_t actors_store_slot_bytes(void);

/* What the spheres of `kinds` kinds, of `bones[kind]` bones each, add to a store. */
size_t actors_store_kinds_bytes(uint32_t kinds, const uint32_t bones[]);

/* Makes a store, zeroed, for a table of `slots` and `kinds` kinds, at most MORK_MAX_ACTOR_KINDS, in place of
   nothing: `store` must hold nothing. False, holding nothing, when there is no memory for it. */
bool actors_store_make(ActorsStore *store, uint32_t slots, uint32_t kinds, const uint32_t bones[]);

/* Lets go what is held, if anything. */
void actors_store_free(ActorsStore *store);

#endif
