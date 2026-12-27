#ifndef MORK_CLIENT_PLANTS_RENDER_H
#define MORK_CLIENT_PLANTS_RENDER_H

#include "beams.h"
#include "camera.h"
#include "carried.h"
#include "light_check.h"
#include "mork_core.h"
#include "plants_scene.h"
#include "sky.h"
#include "sokol_gfx.h"

/* Instanced renderer for faceted-ground trees and loose rocks: one static vertex buffer holding all
   16 procedural shapes in near and far forms, and one transient per-instance buffer written each
   frame. When `worldgen.faceted` is off, creates no GPU resources and submits no draw or timer span. */

/* How the plants are lit and fogged, matching the world's actors and terrain (`uniforms.rs`). */
typedef struct PlantLighting {
    /* A unit vector toward the sun. */
    float sun[4];
    Fog fog;
    /* A face's share of full brightness from the sun square to it, and from the sky looking down
       and up. */
    float shares[4];
    /* The terrain's light curve, its own slot unused. */
    LightCurve curve;
} PlantLighting;

/* Static mesh vertex buffer plus per-frame transient instance buffer, and the trial's broken shapes. */
constexpr int PLANTS_GPU_BUFFERS = 3;

typedef struct PlantsRenderer {
    sg_shader shader;
    sg_pipeline pipeline;
    sg_buffer vertices;
    sg_buffer instances;
    PlantLighting lighting;
    LightCheckShading check;
    PlantMeshTable meshes;
    PlantVertex *owned_vertices;
    PlantScene scene;
    bool gpu_ready;
    /* The trial's (plants_trial.h): the struck plant's own shader, and the line round it. */
    sg_shader struck_shader;
    sg_pipeline struck_pipeline;
    sg_buffer broken_vertices;
} PlantsRenderer;

/* Configures lighting from `view` and `check`. When `faceted` is true, immediately creates GPU
   resources and unpacks the embedded plant meshes; when false, creates nothing until a faceted
   session opens so non-faceted runs stay bit-identical. */
bool plants_render_init(PlantsRenderer *renderer, const MorkViewSettings *view, LightCheckShading check, bool faceted);

/* Invalidates cached columns on content change or rejoin. */
void plants_render_reset(PlantsRenderer *renderer);

/* Releases all GPU and heap resources held by `renderer`. */
void plants_render_shutdown(PlantsRenderer *renderer);

/* Outside any pass: prepares visible plants and uploads their per-instance buffer when `faceted` is
   true; does nothing when `faceted` is false. */
bool plants_render_upload(PlantsRenderer *renderer, MorkCore *core, const Camera *camera, float aspect, bool faceted,
                          bool fetch_from_core);

/* Inside the world pass: draws every non-empty (shape, form) bucket under `GPU_SPAN_PLANTS`, or
   returns immediately without touching the GPU when no plants are visible. */
void plants_render_draw(const PlantsRenderer *renderer, const Camera *camera, float aspect, const SkyUniforms *sky,
                        const CarriedLights *carried, const CarriedUniforms *seen, const BeamLights *beams,
                        const BeamUniforms *beamed);

/* The trial's: the struck plant of the shot being taken, and, as `line`, the line round it, which goes last. */
void plants_render_struck(const PlantsRenderer *renderer, const Camera *camera, float aspect, const float pixel[static 2],
                          bool line, const SkyUniforms *sky, const CarriedLights *carried,
                          const CarriedUniforms *seen, const BeamLights *beams, const BeamUniforms *beamed);

#endif
