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

/* Instanced renderer for faceted-ground trees and loose rocks: one static vertex and one static index
   buffer holding all 16 procedural shapes in near and far forms and as damage of each stage and side leaves
   them, and one transient per-instance buffer written each frame. A blow uploads nothing: a struck plant is
   drawn from other indices. When `worldgen.faceted` is off, creates no GPU resources and submits no draw or timer span. */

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

/* The cracks of struck rocks, as the look has them (MorkCrackLook), for their vertex stage. */
typedef struct PlantCracks {
    /* Linear. */
    float colour[4];
    /* By stage: half a line's width in metres, and its opacity. */
    float stages[MORK_CRACK_STAGES][4];
} PlantCracks;

/* What a frame's draw drew of what marks plants: those it drew struck, a tree's broken part or a rock's cracks, and
   whether it drew the line about the one aimed at. */
typedef struct PlantsMarked {
    uint32_t struck;
    bool aimed;
} PlantsMarked;

/* What the counted frames drew of them, by which a run that times struck plants says that it drew them in every
   frame: the fewest and the most struck, and in how many frames a line. */
typedef struct PlantsMarkedSpread {
    uint64_t frames;
    uint32_t fewest_struck;
    uint32_t most_struck;
    uint64_t aimed_frames;
} PlantsMarkedSpread;

/* Counts a frame that drew `drawn` into `spread`. */
void plants_marked_count(PlantsMarkedSpread *spread, PlantsMarked drawn);

/* Prints `struck: <fewest> to <most> plants, one aimed at in <aimed> of <frames> frames`, when any frame was
   counted. */
void plants_marked_report(const PlantsMarkedSpread *spread);

/* Static mesh vertex and index buffers plus per-frame transient instance buffer. */
constexpr int PLANTS_GPU_BUFFERS = 3;

/* A way of drawing the plants' vertices. */
typedef struct PlantPass {
    sg_shader shader;
    sg_pipeline pipeline;
} PlantPass;

typedef struct PlantsRenderer {
    /* The plants whole or broken, the cracks over struck rocks, and the line about the one aimed at. */
    PlantPass solid;
    PlantPass cracks;
    PlantPass line;
    sg_buffer vertices;
    sg_buffer indices;
    sg_buffer instances;
    PlantLighting lighting;
    LightCheckShading check;
    PlantCracks crack_look;
    MorkPlantMark mark;
    PlantMeshTable meshes;
    PlantScene scene;
    bool gpu_ready;
} PlantsRenderer;

/* Configures lighting from `view` and `check`, and the cracks and the mark from `look`, and opens the renderer when
   `faceted` is true (plants_render_open); when false, creates nothing until faceted content is held, so non-faceted
   runs stay bit-identical. */
bool plants_render_init(PlantsRenderer *renderer, const MorkViewSettings *view, const MorkUiLook *look,
                        LightCheckShading check, bool faceted);

/* Makes what drawing plants takes, unless it is there: creates the GPU resources, unpacks the embedded plant meshes and
   opens the scene. For whenever faceted content comes to be held, before a frame of it. False, after saying why on
   stderr, when it cannot; nothing is then held, and it can be tried again. */
bool plants_render_open(PlantsRenderer *renderer);

/* Invalidates cached columns on content change or rejoin. */
void plants_render_reset(PlantsRenderer *renderer);

/* Releases all GPU and heap resources held by `renderer`. */
void plants_render_shutdown(PlantsRenderer *renderer);

/* Outside any pass: prepares visible plants and uploads their per-instance buffer when `faceted` is
   true, for which the renderer must be open, as this makes nothing; does nothing when `faceted` is false. */
bool plants_render_upload(PlantsRenderer *renderer, MorkCore *core, const Camera *camera, float aspect, bool faceted,
                          bool fetch_from_core);

/* Inside the world pass, whose picture is `height_px` high: draws every non-empty (shape, form) bucket, the
   struck ones and the line about the one aimed at under `GPU_SPAN_PLANTS`, or returns immediately
   without touching the GPU when no plants are visible. Says which marks it drew. */
PlantsMarked plants_render_draw(const PlantsRenderer *renderer, const Camera *camera, float aspect, float height_px,
                                const SkyUniforms *sky, const CarriedLights *carried, const CarriedUniforms *seen,
                                const BeamLights *beams, const BeamUniforms *beamed, const ShadeUniforms *shade);

#endif
