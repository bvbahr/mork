#ifndef RENDER_H
#define RENDER_H

#include <stdbool.h>

#include "actors_core.h"
#include "sokol_gfx.h"

// Draws the crowd as one instanced draw per mob kind: each kind's static mesh, skinned in the
// vertex shader from the core's palette, which lives in an RGBA32F texture with one row per actor
// and three texels per bone. Everything is camera-relative: the camera sits at the origin.

enum { RENDER_MAX_KINDS = 8 };

typedef struct Camera {
    ActorsPosition eye;
    float forward[3]; // unit
    float fov_y;      // radians
} Camera;

typedef struct Renderer {
    sg_pipeline actor_pipeline, ground_pipeline;
    sg_buffer vertices[RENDER_MAX_KINDS], indices[RENDER_MAX_KINDS];
    int index_counts[RENDER_MAX_KINDS];
    int kind_count;
    sg_image palette;
    sg_view palette_view;
    sg_sampler nearest;
    sg_buffer placements;
    sg_buffer ground;
    int capacity;
} Renderer;

bool render_init(Renderer *renderer, ActorsCore *core, int kind_count, int capacity, int max_bones);
void render_shutdown(Renderer *renderer);

// Copies the view's palette rows and placements to the GPU, before any pass of the frame.
void render_upload(Renderer *renderer, const ActorsView *view);

// The ground at height `ground` (a point on it) and the crowd, inside the frame's pass.
void render_draw(const Renderer *renderer, const ActorsView *view, const Camera *camera, ActorsPosition ground,
                 float aspect);

#endif
