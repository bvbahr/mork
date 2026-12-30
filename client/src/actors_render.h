#ifndef MORK_CLIENT_ACTORS_RENDER_H
#define MORK_CLIENT_ACTORS_RENDER_H

#include <stdint.h>

#include "actors_cull.h"
#include "beams.h"
#include "camera.h"
#include "carried.h"
#include "light_check.h"
#include "sky.h"
#include "mork_core.h"
#include "sokol_gfx.h"

/* Draws the actors as one instanced draw per kind and level of detail that has any actor the view
   may see (actors_cull.h), and submits no other: the kind's static mesh at the level the core picked for the actor by its distance, every vertex moved
   rigidly by its bone's transform from the core's palette, which lives in an RGBA32F texture with
   one row per actor and three texels per bone, placed relative to the camera. A kind the core says is
   drawn depth first (`MorkActorMesh::depth_first`) is drawn twice where it is drawn by its own mesh: its
   depth alone, then its light on the pixels where that depth stands, so that what a nearer part covers is
   not lit. GL only for now: the shaders are GLSL. */

/* How the actors are lit and fogged, from content: the fragment stage's uniforms but the sky's
   (`SkyUniforms`), laid out as it takes them. */
typedef struct ActorLighting {
    /* A unit vector toward the sun. */
    float sun[4];
    Fog fog;
    /* A face's share of full brightness from the sun square to it, and from the sky looking down
       and up. */
    float shares[4];
    /* The terrain's light curve, its own slot unused. */
    LightCurve curve;
} ActorLighting;

/* The GPU buffers the renderer holds at most: a vertex and an index buffer for each kind's mesh at each
   level, then the placements, the instances and the flashlight shades. */
constexpr int ACTORS_GPU_BUFFERS = 2 * MORK_MAX_ACTOR_KINDS * MORK_MAX_ACTOR_LEVELS + 3;

/* What draws the actors. The pipelines, their shaders, the sampler and the lighting are kept from the first hold to
   the shutdown. All the rest is made from the content and the table's slots and is one session's after another's for as
   long as they are the same: actors_render_hold makes it and actors_render_let_go gives it back. */
typedef struct ActorsRenderer {
    /* The stages that light an actor, for both pipelines that do, those that lay its depth alone, and in a check
       run those that mark where it is to be lit. */
    sg_shader lit_shader;
    sg_shader depth_shader;
    sg_shader marked_shader;
    /* What draws an actor at once, and what draws one depth first: the check run's marks, the depth, then the
       light where that depth stands. */
    sg_pipeline at_once;
    sg_pipeline marked;
    sg_pipeline depth;
    sg_pipeline seen;
    ActorLighting lighting;
    /* Which of the core's loads of content the rest was made from (MorkContent::load). */
    uint64_t content_load;
    /* Each kind's mesh at each of its levels, level 0 the whole mesh. */
    sg_buffer vertices[MORK_MAX_ACTOR_KINDS][MORK_MAX_ACTOR_LEVELS];
    sg_buffer indices[MORK_MAX_ACTOR_KINDS][MORK_MAX_ACTOR_LEVELS];
    uint32_t vertex_counts[MORK_MAX_ACTOR_KINDS][MORK_MAX_ACTOR_LEVELS];
    uint32_t index_counts[MORK_MAX_ACTOR_KINDS][MORK_MAX_ACTOR_LEVELS];
    /* Whether each is drawn depth first. */
    bool depth_first[MORK_MAX_ACTOR_KINDS][MORK_MAX_ACTOR_LEVELS];
    /* Each kind's bones, which every drawn actor of it poses. */
    uint32_t bones[MORK_MAX_ACTOR_KINDS];
    uint32_t kind_count;
    uint32_t level_count;
    sg_image palette;
    sg_view palette_view;
    sg_sampler nearest;
    /* The placements, instances and packed flashlight shades of the actors the view may see, written each frame. */
    sg_buffer placements;
    sg_buffer instances;
    sg_buffer shades;
    sg_view shades_view;
    /* The actors' arrays in the client's memory, for `capacity` actors, the rows of the palette, of `row_floats`
       floats each, and the row count of the last upload. */
    ActorsStore store;
    uint32_t capacity;
    uint32_t row_floats;
    uint32_t rows;
    /* How many submitted actors in a live beam lacked a valid shade record and will walk on the GPU. */
    uint32_t walked;
    /* The rows with their feet on the picture that the last cull did not submit (actors_cull_left_out). */
    uint32_t left_out;
    /* Each kind's rows at each level as last uploaded: what there is to draw, until the next upload. */
    MorkKindRange drawn[MORK_MAX_ACTOR_KINDS][MORK_MAX_ACTOR_LEVELS];
    /* Where each kind's visible actors at each level lie in the buffers, as last culled. */
    MorkKindRange submitted[MORK_MAX_ACTOR_KINDS][MORK_MAX_ACTOR_LEVELS];
} ActorsRenderer;


/* The kinds the held content has and each's bones, what the store is laid by. False, after saying why on stderr,
   when the core gives an error or holds more kinds than the renderer draws. */
bool actors_render_kinds(MorkCore *core, uint32_t *kinds, uint32_t bones[static MORK_MAX_ACTOR_KINDS]);

/* Whether the renderer is made, for a table of `slots` and from the very load of content the core holds. */
bool actors_render_made_for(const ActorsRenderer *renderer, const MorkCore *core, uint32_t slots);

/* Makes what a session whose table has `slots` draws the held content's actors with: the client's arrays, every
   kind's meshes, and room on the GPU for `slots` actors, each palette row as wide as the kind of the most bones
   takes; and, the first time, the pipelines and the sampler, lit and fogged as `view` says and drawn as `check` says
   for the light check. The renderer must hold nothing of an earlier session (actors_render_let_go). False, holding
   nothing of the session, after saying why on stderr, when the core gives an error, there is no memory or the GPU
   refuses. */
bool actors_render_hold(ActorsRenderer *renderer, MorkCore *core, uint32_t slots, const MorkViewSettings *view,
                        LightCheckShading check);

/* Gives back what actors_render_hold made from the content and the slots, on the GPU and in the client's memory;
   nothing when it holds none. Outside a pass, as the GPU may still be drawing earlier frames with it, which it keeps
   what they read for. */
void actors_render_let_go(ActorsRenderer *renderer);

/* Gives back everything. */
void actors_render_shutdown(ActorsRenderer *renderer);

/* Copies the view's palette rows to the GPU and keeps its placements, lights and boxes, before the
   frame's cull. They stay drawn until the next upload, so the view may be gone by the draw. */
void actors_render_upload(ActorsRenderer *renderer, const MorkActorsView *view);

/* Writes to the GPU the actors last uploaded that `camera` may see, before the frame's draw of them
   from that camera, and uploads packed per-bone flashlight shade records when `beams_live` is nonzero:
   every frame, as the camera and the beams move whether or not the actors do, and after the frame's
   beams are uploaded. False, after saying why on stderr, when the core gives an error. */
bool actors_render_cull(ActorsRenderer *renderer, MorkCore *core, const Camera *camera, float aspect,
                        uint64_t beams_live);

/* Inside the world's pass, under the frame's sky, lit by the carried lights `seen` lists from `carried`
   and the beams `beamed` lists from `beams`. */
void actors_render_draw(const ActorsRenderer *renderer, const Camera *camera, float aspect, const SkyUniforms *sky,
                        const CarriedLights *carried, const CarriedUniforms *seen, const BeamLights *beams,
                        const BeamUniforms *beamed, const ShadeUniforms *shade);

/* The load last uploaded and culled: the actors there are to draw, in all, of each kind and at each
   level, and the bones posed; of those, the actors submitted as the view may see them, in all and at
   each level, the vertices and triangles their meshes hold and the instanced draws (one for each kind and
   level that has any, two for one drawn depth first); and of the submitted, those in a live beam that walked on the GPU for want of
   a valid shade record. */
typedef struct ActorsLoad {
    uint64_t actors;
    uint64_t by_kind[MORK_MAX_ACTOR_KINDS];
    uint64_t by_level[MORK_MAX_ACTOR_LEVELS];
    uint64_t submitted;
    uint64_t submitted_by_level[MORK_MAX_ACTOR_LEVELS];
    /* The submitted actors in a live beam that fell back to GPU walks for want of a valid shade record. */
    uint64_t walked;
    /* The actors whose feet are on the picture and are not submitted. */
    uint64_t left_out;
    uint64_t vertices;
    uint64_t triangles;
    uint64_t draws;
    uint64_t bones;
} ActorsLoad;

ActorsLoad actors_render_load(const ActorsRenderer *renderer);

#endif
