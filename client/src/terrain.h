#ifndef MORK_CLIENT_TERRAIN_H
#define MORK_CLIENT_TERRAIN_H

#include <stdint.h>

#include "beams.h"
#include "camera.h"
#include "carried.h"
#include "light_check.h"
#include "sky.h"
#include "mork_core.h"
#include "sokol_gfx.h"
#include "terrain_cull.h"

/* Draws the terrain the session holds in one draw (D-ZS43UVPNS5JBWJAV), and the pages of ladders' faces
   in a second, with a pipeline of their own that cuts their rails and rungs out, only when any is
   listed: the rest is drawn by a pipeline that never discards (terrain.c). The GPU mirrors the core's
   mesh pages one to one in storage buffers, quads and headers alike, copying only the pages the
   core says changed. Each frame the client lists the runs of the live pages whose chunk the camera
   may see and that hold a face that may point at it, from its own copy of the live pages by sector
   and of the headers (terrain_cull.h), so the terrain last uploaded is still culled for a moving
   camera once the session has ended. What terrain costs the GPU follows the slots it lists, which
   is why it lists runs rather than pages, and the fragments it shades, which is why it lists the
   nearest pages first. The vertex shader makes each quad's four vertices from its packed words,
   placed relative to the camera's chunk, so precision never falls off with distance from the
   world's origin; a page's slots past its quad count draw nothing. GL only for now: the shaders
   are GLSL 4.3, which storage buffers need. */

/* How the world is lit, coloured and fogged, from content: the fragment stage's uniforms but the
   sky's (`SkyUniforms`), laid out as it takes them. */
typedef struct TerrainLight {
    Fog fog;
    /* The light curve, an occluded corner's share in its own slot. */
    LightCurve curve;
    /* Each face's share, by face; two vec4s. */
    float faces[8];
    /* Each block kind's colour, in linear terms. */
    float colours[MORK_BLOCK_KINDS][4];
    /* What each kind's soiled faces go toward, in linear terms, and how far its panels' tones differ from its colour. */
    float dirts[MORK_BLOCK_KINDS][4];
} TerrainLight;

/* The GPU buffers the mirror holds: quads, headers, drawn runs and drawn ladder runs, each with its
   staging buffer. */
constexpr int TERRAIN_GPU_BUFFERS = 12;

typedef struct TerrainRenderer {
    /* The GPU's copies, which the draw reads, and the staging buffers each frame's changes are
       written to and copied from. */
    sg_buffer quads;
    sg_buffer headers;
    sg_buffer drawn;
    sg_buffer ladder_drawn;
    sg_buffer quads_staging;
    sg_buffer headers_staging;
    sg_buffer drawn_staging;
    sg_buffer ladder_drawn_staging;
    /* The runs of natural ground alone, which the look study's facets draw with a pipeline of their own. */
    sg_buffer natural_drawn;
    sg_buffer natural_drawn_staging;
    sg_view natural_drawn_view;
    sg_pipeline natural_pipeline;
    /* The same two from the front alone, for the runs by the eye. Where the smoothing folds a corner through the
       ground, the pocket's back is a dark line close by; far off, on crests above all, the backs fill the slits
       that such folds open. */
    sg_pipeline natural_near_pipeline;
    sg_pipeline even_near_pipeline;
    /* And of those the runs that one light lies on all of. */
    sg_buffer even_drawn;
    sg_buffer even_drawn_staging;
    sg_view even_drawn_view;
    sg_pipeline even_pipeline;
    sg_view quads_view;
    sg_view headers_view;
    sg_view drawn_view;
    sg_view ladder_drawn_view;
    /* The pipeline of every page but those of ladders' faces, and theirs. */
    sg_pipeline pipeline;
    sg_pipeline ladder_pipeline;
    /* The live pages and headers as last uploaded, and the runs drawn as last culled; and for
       which camera and picture they were culled. */
    TerrainCull cull;
    Camera culled_for;
    float culled_aspect;
    /* The frame's changed pages, sorted so neighbours copy as one. */
    uint32_t *changed;
    TerrainLight light;
} TerrainRenderer;

/* Whether the graphics backend in use is one the terrain has shaders for. */
bool terrain_supported(void);

/* Makes the terrain's pipelines anew, for the look study's lab (look.h). False when one does not build. */
bool terrain_remake(TerrainRenderer *renderer);

/* Makes room on the GPU for the pages of a session of `session`, and for their cull, drawn as
   `view` says in the colours of `content`'s blocks, and as `check` says for the light check. False,
   after saying why on stderr, when the GPU cannot hold them or refuses. */
bool terrain_init(TerrainRenderer *renderer, const MorkSessionSpec *session, const MorkViewSettings *view,
                  const MorkContent *content, LightCheckShading check);
/* Colours the world in `content`'s blocks from now on, as once the client holds a server's content. */
void terrain_recolour(TerrainRenderer *renderer, const MorkViewSettings *view, const MorkContent *content);
void terrain_shutdown(TerrainRenderer *renderer);

/* Among the frame's uploads (gpu.h), outside any pass, while a session is held: copies the pages
   the core says changed, keeps the live pages by sector, and tells the core the pages are taken.
   They stay drawn after the session ends. False, after saying why on stderr, when the core gives
   an error or a view the cull was not made for (terrain_cull_take). */
bool terrain_upload(TerrainRenderer *renderer, MorkCore *core, const Camera *camera);

/* Among the frame's uploads, after any terrain_upload, every frame, session or not: copies to the
   GPU the runs of the live pages `camera` may see in a picture `aspect` times as wide as it is tall,
   and those of the pages of ladders' faces apart (terrain_cull_list). */
void terrain_cull(TerrainRenderer *renderer, const Camera *camera, float aspect);

/* Whether the pages last culled are those `camera` may see in a picture `aspect` times as wide as
   it is tall, which a shot checks: terrain culled for another camera goes missing from the picture. */
bool terrain_culled_for(const TerrainRenderer *renderer, const Camera *camera, float aspect);

/* Before the frame's cull: what it takes for lit or shaded by more than the sky, from the carried lights and the
   beams the frame's camera sees and the look study's figures. */
void terrain_stirred(TerrainRenderer *renderer, const CarriedUniforms *seen, const BeamUniforms *beamed);

/* Inside the world's pass: the pages last culled, under the frame's sky, lit by the carried lights
   `seen` lists from `carried` and the beams `beamed` lists from `beams`. */
void terrain_draw(const TerrainRenderer *renderer, const Camera *camera, float aspect, const SkyUniforms *sky,
                  const CarriedLights *carried, const CarriedUniforms *seen, const BeamLights *beams,
                  const BeamUniforms *beamed);

#endif
