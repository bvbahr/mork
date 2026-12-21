#ifndef MORK_CLIENT_LOOK_H
#define MORK_CLIENT_LOOK_H

/* The look study's prototype (task/look-study), never merged: the parts a softer, painted look is made
   of, each switched by its name in MORK_LOOK (comma separated), over the real client's render path.

   What is faked here, and would be built otherwise:
   - `ramps` eases the drawn ground alone, from a map of the topmost surface built in the client: the
     sim still walks steps, and ground under an overhang keeps its steps;
   - `shadow` sweeps that same map along the sun, on the CPU, whenever pages change;
   - `actor` draws the study's own figures at places a file gives, in place of the actors told. */

#include <stdint.h>

#include "camera.h"
#include "mork_core.h"
#include "sky.h"
#include "sokol_gfx.h"
#include "world_target.h"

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
    LOOK_PARTS,
} LookPart;

/* The buffers the study adds to the pool. */
constexpr int LOOK_GPU_BUFFERS = 4;

#define LOOK_BODIES 8
/* The ground map's bindings: a storage buffer's is its own in each stage. */
#define LOOK_GROUND_VS 5
#define LOOK_GROUND_FS 6

typedef struct LookUniforms {
    /* ramps, sun, texture (-1: its colours alone), shadow; haze, sky, coarse (1 lit, 2 eased), warm. */
    float parts[2][4];
    /* Toward the sun, and how much of it is day. */
    float sun[4];
    /* The eye in voxels, x and z around the ground map's edge, y absolute. */
    float eye[4];
    /* Each study figure's feet from the eye, in metres, and its height. */
    float bodies[LOOK_BODIES][4];
    /* The study's torch from the eye, in metres, and its level: what lights the grass and the figures,
       which read no light of the world's. The ground takes the sim's own carried light. */
    float torch[4];
} LookUniforms;

#define LOOK_UNIFORMS                                                                                                  \
    [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = 2, .glsl_name = "look_parts" },                              \
    [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "look_sun" },                                                  \
    [2] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "look_eye" },                                                  \
    [3] = { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = LOOK_BODIES, .glsl_name = "look_bodies" },                \
    [4] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "look_torch" }

/* The shared GLSL: the ground map, and in a fragment stage the shading over it. */
extern const char *const LOOK_VS_GLSL;
extern const char *const LOOK_FS_GLSL;

/* Whether any part is on. */
bool look_on(void);
bool look_has(LookPart part);

/* The layer of the surface texture for a block of `colour`, sRGB. */
float look_layer(const float colour[4]);

/* What each of `content`'s blocks is to the ground. */
void look_take_kinds(const MorkContent *content);

bool look_init(int width, int height);
void look_shutdown(void);
/* After the pages changed, or the eye left its chunk: rebuilds the ground map. */
void look_ground(const MorkTerrain *terrain, const Camera *camera);
void look_frame(const Camera *camera, const SkyUniforms *sky);
const LookUniforms *look_uniforms(void);
sg_view look_ground_view(void);
sg_view look_surface_view(void);
sg_sampler look_surface_sampler(void);

/* Inside the world's pass, before and after the terrain. */
void look_draw_figures(const Camera *camera, float aspect, const SkyUniforms *sky, const Fog *fog,
                       const LightCurve *curve);
void look_draw_after(const Camera *camera, float aspect, const SkyUniforms *sky, const Fog *fog,
                     const LightCurve *curve);

/* Outside any pass: the world's picture with bloom and tone, and the image to show and shoot. */
void look_post(const WorldTarget *target);
sg_image look_shown(const WorldTarget *target);
sg_view look_shown_texture(const WorldTarget *target);

#endif
