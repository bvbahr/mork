#ifndef MORK_CLIENT_LOOK_H
#define MORK_CLIENT_LOOK_H

/* The look study's prototype (task/look-study), never merged: the parts a softer, painted look is made
   of, each switched by its name in MORK_LOOK (comma separated), over the real client's render path.

   What is faked here, and would be built otherwise:
   - `ramps` eases the drawn ground alone, from a map of the topmost surface built in the client: the
     sim still walks steps, and ground under an overhang keeps its steps;
   - `shadow` sweeps that same map along the sun, on the CPU, whenever pages change;
   - `actor` draws the study's own figures at places a file gives, in place of the actors told;
   - `facets` moves the ground's corners once more on the client's main thread (look_facets.h), and in a
     cave the study's torch lights the ground as a light of its own, where the sim has none;
   - with MORK_LOOK_FIELD set, the ground is the stage of core/src/look_ground, drawn in place of the terrain. */

#include <stdint.h>

#include "camera.h"
#include "gpu.h"
#include "look_facets.h"
#include "look_tune.h"
#include "mork_core.h"
#include "sky.h"
#include "sokol_gfx.h"
#include "world_target.h"

/* A quad's words as `mesh::Quad` packs them (core/src/world/mesh.rs): the block's number is six bits, and a face with
   a slid corner, which is one voxel square and of every voxel, holds its slides where size and level stand. */
static inline uint32_t look_quad_block(const uint32_t *words)
{
    return words[1] & 63u;
}

static inline uint32_t look_quad_level(const uint32_t *words)
{
    return words[0] >> 31 ? 0 : words[1] >> 24;
}

/* Its width (`side` 0) or height (1), in voxels. */
static inline int32_t look_quad_size(const uint32_t *words, int side)
{
    return words[0] >> 31 ? 1 : (int32_t)(words[0] >> (18 + 4 * side) & 15) + 1;
}

typedef enum LookPart {
    LOOK_RAMPS,
    /* Shading by a warm sun and a cool sky, by the normal. */
    LOOK_SUN,
    LOOK_TEXTURE,
    LOOK_SHADOW,
    LOOK_HAZE,
    LOOK_SKY,
    LOOK_BLOOM,
    LOOK_TONE,
    LOOK_GRASS,
    LOOK_ACTOR,
    /* Block light in a fire's colour. */
    LOOK_WARM,
    /* Coarse ground lit by its slope, its steps kept. */
    LOOK_COARSE_LIT,
    /* Coarse ground eased as fine ground is. */
    LOOK_COARSE_EASED,
    /* The study's trees and rocks, placed by hand: content the world has none of, not a part of the look. */
    LOOK_TREES,
    /* The surfaces' colours without their texture. */
    LOOK_MUTED,
    /* The ground in flat facets, each of one colour, and built blocks worn: the shaders of client/look. The
       parts below are its own and do nothing without it. */
    LOOK_FACETS,
    /* Sparse clumps of broad blades, in place of `grass`. */
    LOOK_TUFTS,
    /* The palettes, which set sun, sky, haze, surfaces and tone together: the first where neither is on. */
    LOOK_WARM_WORN,
    LOOK_COLD_BLEAK,
    /* The ground near the study's torch lit by the way it faces it. */
    LOOK_TORCH_FACING,
    /* The world drawn at 4 samples a pixel, and resolved before bloom and tone. */
    LOOK_MSAA,
    /* A pass over the finished picture that smooths its edges (client/look/edges.frag.glsl). */
    LOOK_SMOOTH_EDGES,
    /* For measuring: `facets` with the ground's back faces culled, as a mesh with no folds would have them. */
    LOOK_ONE_SIDED,
    /* For measuring, and no part of the look, so that the plain client takes it too: the terrain's pixels in a
       flat colour, with nothing worked out. */
    LOOK_BARE_PIXELS,
    /* For measuring: `facets` without the ground that no light reaches, and without all but the evenly lit. */
    LOOK_SKIP_DARK,
    LOOK_SKIP_REST,
    LOOK_PARTS,
} LookPart;

/* The buffers the study adds to the pool. */
constexpr int LOOK_GPU_BUFFERS = 10;

#define LOOK_BODIES 8
/* The ground map's bindings: a storage buffer's is its own in each stage. */
#define LOOK_GROUND_VS 5
#define LOOK_GROUND_FS 6
/* How the faceted ground's corners are moved, MOVED_WORDS (look_facets.h) a quad, in the terrain's vertex stage. */
#define LOOK_MOVED_VS 7

typedef struct LookUniforms {
    /* ramps, sun, texture (-1: its colours alone), shadow; haze, sky, coarse (1 lit, 2 eased), warm. */
    float parts[2][4];
    /* Toward the sun, and how much of it is day. */
    float sun[4];
    /* The eye in voxels, x and z around the ground map's edge, y absolute; and whether it stands in the
       open, above its column's top. */
    float eye[4];
    /* Each study figure's feet from the eye, in metres, and its height. */
    float bodies[LOOK_BODIES][4];
    /* The study's torch from the eye, in metres, and its level: what lights the grass and the figures,
       which read no light of the world's. The ground takes the sim's own carried light. */
    float torch[4];
    /* facets, torch-facing, the palette (0 warm, 1 cold), whether the study stands in a cave: 2 where the
       ground is the field's, whose places carry their own sky light. */
    float more[4];
    LookTuneValues tune;
} LookUniforms;

#define LOOK_UNIFORMS                                                                                                  \
    [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = 2, .glsl_name = "look_parts" },                              \
    [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "look_sun" },                                                  \
    [2] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "look_eye" },                                                  \
    [3] = { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = LOOK_BODIES, .glsl_name = "look_bodies" },                \
    [4] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "look_torch" },                                             \
    [5] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "look_more" },                                              \
    [6] = { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = LOOK_TUNES, .glsl_name = "look_tune" }

/* The terrain stages' GLSL: the ground map, and in the fragment stage the shading over it. */
const char *look_terrain_vs(void);
const char *look_terrain_fs(void);

/* Whether any part is on. */
bool look_on(void);
bool look_has(LookPart part);
/* The samples a pixel of the world's target and of every pipeline that draws to it, the same all run long. */
int look_samples(void);
/* The version line of a shader that draws in the world pass, and SPAN, which goes before what its stages
   hand on by place: at several samples a pixel it is read inside the face, as a face that covers no pixel's
   middle would else be lit from past its edge. */
const char *look_glsl_version(void);

/* The layer of the surface texture for a block of `colour`, sRGB. */
float look_layer(const MorkContent *content, size_t kind);

/* What each of `content`'s blocks is to the ground. */
void look_take_kinds(const MorkContent *content);

/* `pages` is how many the terrain's pages are. */
bool look_init(int width, int height, uint32_t pages);
void look_shutdown(void);
/* Each frame, whether every chunk of the view is held and meshed, and how many are: the faceted ground waits
   for them all, or until no more come for a while, as the view from a cave stops short of whole. */
void look_view_whole(bool whole, uint32_t held);
/* After the pages changed, or the eye left its chunk: rebuilds the ground map. */
void look_ground(const MorkTerrain *terrain, const Camera *camera);
/* In the frame the faceted ground was built anew, every page as it is to be drawn, or null. */
const uint32_t *look_pages(void);
/* Whether the faceted ground stands on the whole view and none of it has changed for a while, so that the
   frames from here on hold no build of it; true with no `facets`. */
bool look_settled(void);
/* Whether the run waits for the view to settle before it flies its path and is timed: with `facets`, and
   where MORK_LOOK says where to stand, as the word `at:<viewpoint>`, which alone leaves the look as it is. */
bool look_settles(void);
/* Leaves `view` the one viewpoint MORK_LOOK says to stand at, if it says one. False, after saying so, when
   the content has none of that name. */
bool look_stand(MorkViewSettings *view);
/* Whether the faceted ground still lacks some of the view, or its build. */
bool look_unbuilt(void);
/* What the terrain's cull leaves runs out by, under `facets` (look_facets.h). */
const FacetRuns *look_runs(void);
void look_frame(const Camera *camera, const SkyUniforms *sky);
/* Each frame, before the world's pass: which pieces of the dress the house of blocks still holds up, by the chunks
   as `core` holds them. */
void look_dress(MorkCore *core);
/* The block kind whose faces the dress draws in the terrain's place up close, or 0. */
int look_unseen_kind(void);
const LookUniforms *look_uniforms(void);
sg_view look_ground_view(void);
sg_view look_surface_view(void);
sg_view look_moved_view(void);
/* Said before `look_ground` in a frame that is to be saved. */
void look_shot_due(void);
sg_sampler look_surface_sampler(void);

/* Whether the ground is the field's, and inside the world's pass its drawing, in place of the terrain's. */
bool look_field_on(void);
void look_field_draw(const Camera *camera, float aspect, const SkyUniforms *sky, const Fog *fog,
                     const LightCurve *curve);

/* Inside the world's pass, before and after the terrain. */
void look_draw_figures(const Camera *camera, float aspect, const SkyUniforms *sky, const Fog *fog,
                       const LightCurve *curve);
void look_draw_after(const Camera *camera, float aspect, const SkyUniforms *sky, const Fog *fog,
                     const LightCurve *curve);

/* For the tour (look_tour.h): the figures of the file at `path` from here on; `drawn` false leaves them and
   their shadows out of the frame but keeps the light the first one carries, and `torch` false puts that out.
   False when the file cannot be read. */
bool look_show_figures(const char *path, bool drawn, bool torch);
/* What of the figures the last frame submitted. */
typedef struct LookDrawn {
    uint32_t draws;
    uint64_t vertices;
} LookDrawn;
LookDrawn look_drawn(void);

/* Outside any pass: the bloom of the world's picture. */
void look_post(const WorldTarget *target);
/* In the window's pass: draws the world's picture with the bloom, the tone and the smoothed edges laid on, or
   returns false when the look lays nothing on it. */
bool look_show(const WorldTarget *target);
/* Outside any pass: the same picture as an image, drawn now, for a shot. */
sg_image look_shown(const WorldTarget *target);

/* What the study's own spans of the frame cost the GPU: takes a frame's times, forgets them all, and prints
   them as the run ends. */
void look_take_times(const GpuTimes *times);
void look_forget_times(void);
void look_report_times(void);

/* The lab, for trying looks with no rebuild and no new visit: with MORK_LOOK_LAB=<dir> the client keeps its
   visit and draws only what <dir>/ask asks, lines of `parts`, `tune`, `figures`, `field <options>`, `wait <ms>`, `quit` and
   `shot <png> <eye x y z> <target x y z>`; it takes the ask, reads the shaders again from
   MORK_LOOK_GLSL=<dir>, and writes <dir>/done once every shot is saved. */
bool look_lab_on(void);
/* Whether there is nothing to draw. */
bool look_lab_idle(void);
/* Places `camera` for the shot at hand once the visit is `playable`; sets `*remade` when the terrain's
   pipelines are to be made again, and `*quit`. */
void look_lab_place(Camera *camera, bool playable, bool *remade, bool *quit);
/* Whether the frame is one to save: the lab draws no other, so that the world loads the sooner. */
bool look_lab_draws(void);
/* The file this frame is to be saved as, or null. */
const char *look_lab_shot(void);
/* After a shot is saved: says so once it was the last. */
void look_lab_done(void);

#endif
