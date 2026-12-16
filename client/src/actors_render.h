#ifndef MORK_CLIENT_ACTORS_RENDER_H
#define MORK_CLIENT_ACTORS_RENDER_H

#include <stdint.h>

#include "beams.h"
#include "camera.h"
#include "carried.h"
#include "light_check.h"
#include "sky.h"
#include "mork_core.h"
#include "sokol_gfx.h"

/* Draws the actors as one instanced draw per kind and level of detail that has any actor: the
   kind's static mesh at the level the core picked for the actor by its distance, every vertex moved
   rigidly by its bone's transform from the core's palette, which lives in an RGBA32F texture with
   one row per actor and three texels per bone, placed relative to the camera. GL only for now: the
   shaders are GLSL. */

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

/* An actor's light as its vertex stage takes it: the sky light and the block light its body stands in. */
typedef struct ActorLightLevels {
    float sky;
    float block;
} ActorLightLevels;

/* The GPU buffers the renderer holds at most: a vertex and an index buffer for each kind's mesh at each
   level, then the placements and the lights. */
constexpr int ACTORS_GPU_BUFFERS = 2 * MORK_MAX_ACTOR_KINDS * MORK_MAX_ACTOR_LEVELS + 2;

typedef struct ActorsRenderer {
    sg_pipeline actor_pipeline;
    ActorLighting lighting;
    /* Each kind's mesh at each of its levels, level 0 the whole mesh. */
    sg_buffer vertices[MORK_MAX_ACTOR_KINDS][MORK_MAX_ACTOR_LEVELS];
    sg_buffer indices[MORK_MAX_ACTOR_KINDS][MORK_MAX_ACTOR_LEVELS];
    uint32_t vertex_counts[MORK_MAX_ACTOR_KINDS][MORK_MAX_ACTOR_LEVELS];
    uint32_t index_counts[MORK_MAX_ACTOR_KINDS][MORK_MAX_ACTOR_LEVELS];
    /* Each kind's bones, which every drawn actor of it poses. */
    uint32_t bones[MORK_MAX_ACTOR_KINDS];
    uint32_t kind_count;
    uint32_t level_count;
    sg_image palette;
    sg_view palette_view;
    sg_sampler nearest;
    sg_buffer placements;
    /* Each row's light, as the vertex stage takes it, and the actors there is room for. */
    sg_buffer lights;
    ActorLightLevels *light_levels;
    uint32_t capacity;
    /* Each kind's rows at each level as last uploaded: what is drawn, until the next upload. */
    MorkKindRange drawn[MORK_MAX_ACTOR_KINDS][MORK_MAX_ACTOR_LEVELS];
} ActorsRenderer;

/* Whether the graphics backend in use is one the renderer has shaders for. */
bool actors_render_supported(void);

/* Uploads every kind's mesh and makes room for `capacity` actors of at most `row_floats` palette
   floats each, lit and fogged as `view` says, and drawn as `check` says for the light check. False,
   after saying why on stderr, when the core gives an error or the GPU refuses. */
bool actors_render_init(ActorsRenderer *renderer, MorkCore *core, uint32_t capacity, uint32_t row_floats,
                        const MorkViewSettings *view, LightCheckShading check);
void actors_render_shutdown(ActorsRenderer *renderer);

/* Copies the view's palette rows and placements to the GPU, before the frame's draws of them. They
   stay drawn until the next upload, so the view may be gone by the draw. */
void actors_render_upload(ActorsRenderer *renderer, const MorkActorsView *view);

/* Inside the world's pass, under the frame's sky, lit by the carried lights `seen` lists from `carried`
   and the beams `beamed` lists from `beams`. */
void actors_render_draw(const ActorsRenderer *renderer, const Camera *camera, float aspect, const SkyUniforms *sky,
                        const CarriedLights *carried, const CarriedUniforms *seen, const BeamLights *beams,
                        const BeamUniforms *beamed);

/* The load last uploaded: the actors drawn, in all, of each kind and at each level, the vertices and
   triangles their meshes hold, the instanced draws (the kinds and levels that have an actor) and the
   bones posed. */
typedef struct ActorsLoad {
    uint64_t actors;
    uint64_t by_kind[MORK_MAX_ACTOR_KINDS];
    uint64_t by_level[MORK_MAX_ACTOR_LEVELS];
    uint64_t vertices;
    uint64_t triangles;
    uint64_t draws;
    uint64_t bones;
} ActorsLoad;

ActorsLoad actors_render_load(const ActorsRenderer *renderer);

#endif
