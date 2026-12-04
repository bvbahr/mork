#ifndef MORK_CLIENT_ACTORS_RENDER_H
#define MORK_CLIENT_ACTORS_RENDER_H

#include <stdint.h>

#include "mork_core.h"
#include "sokol_gfx.h"

/* Draws the actors as one instanced draw per kind: each kind's static mesh, every vertex moved
   rigidly by its bone's transform from the core's palette, which lives in an RGBA32F texture with
   one row per actor and three texels per bone. Everything is relative to the camera, which sits at
   the origin, so precision never falls off with distance from the world's. GL only for now: the
   shaders are GLSL. */

/* The colour the actors' fog fades to, which the sky behind them is to be cleared to. */
extern const sg_color ACTORS_SKY;

typedef struct Camera {
    MorkPosition eye;
    /* A unit vector. */
    float forward[3];
    /* Radians. */
    float fov_y;
} Camera;

typedef struct ActorsRenderer {
    sg_pipeline actor_pipeline;
    sg_pipeline ground_pipeline;
    sg_buffer vertices[MORK_MAX_ACTOR_KINDS];
    sg_buffer indices[MORK_MAX_ACTOR_KINDS];
    uint32_t index_counts[MORK_MAX_ACTOR_KINDS];
    uint32_t kind_count;
    sg_image palette;
    sg_view palette_view;
    sg_sampler nearest;
    sg_buffer placements;
    sg_buffer ground;
    /* Each kind's rows as last uploaded: what is drawn, until the next upload. */
    MorkKindRange drawn[MORK_MAX_ACTOR_KINDS];
} ActorsRenderer;

/* Whether the graphics backend in use is one the renderer has shaders for. */
bool actors_render_supported(void);

/* Uploads every kind's mesh and makes room for `capacity` actors of at most `row_floats` palette
   floats each. False, after saying why on stderr, when the core or the GPU refuses. */
bool actors_render_init(ActorsRenderer *renderer, MorkCore *core, uint32_t capacity, uint32_t row_floats);
void actors_render_shutdown(ActorsRenderer *renderer);

/* Copies the view's palette rows and placements to the GPU, before the frame's draws of them. They
   stay drawn until the next upload, so the view may be gone by the draw. */
void actors_render_upload(ActorsRenderer *renderer, const MorkActorsView *view);

/* Inside the frame's pass: the ground at the height of `ground`, then the actors. */
void actors_render_ground(const ActorsRenderer *renderer, const Camera *camera, MorkPosition ground, float aspect);
void actors_render_draw(const ActorsRenderer *renderer, const Camera *camera, float aspect);

#endif
