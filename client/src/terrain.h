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
    /* Of the view distance in use, which the window sets each frame. */
    Fog fog;
    /* The light curve, an occluded corner's share in its own slot. */
    LightCurve curve;
    /* Each face's share, by face; two vec4s. */
    float faces[8];
    /* Each block kind's colour, in linear terms. */
    float colours[MORK_BLOCK_KINDS][4];
} TerrainLight;

/* The GPU buffers the mirror holds: quads, headers, drawn runs and drawn ladder runs, each with its
   staging buffer. */
constexpr int TERRAIN_GPU_BUFFERS = 8;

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
    /* Each page's mesh level (0, 1, 2), recorded on upload for reporting. */
    uint8_t *page_levels;
    uint32_t last_dirty_pages;
    uint64_t last_upload_bytes;
    TerrainLight light;
} TerrainRenderer;

typedef struct TerrainLevelStats {
    uint32_t runs;
    uint32_t quads;
    uint32_t min_ring;
    uint32_t max_ring;
} TerrainLevelStats;

/* Makes what draws terrain whatever a session's size, drawn as `view` says in the colours of `content`'s
   blocks, and as `check` says for the light check; it holds no pages yet. False, after saying why on stderr,
   when the GPU refuses. */
bool terrain_init(TerrainRenderer *renderer, const MorkViewSettings *view, const MorkContent *content,
                  LightCheckShading check);
/* Makes room on the GPU for the pages of a session of `session`, and for their cull, in place of what was held,
   and says in `gpu_bytes` what the GPU's takes. False, after saying why on stderr, when the GPU or the memory
   cannot hold them, and then holds none. */
bool terrain_hold(TerrainRenderer *renderer, const MorkSessionSpec *session, uint64_t *gpu_bytes);
/* The most mesh pages the GPU can draw from: what one storage buffer holds. */
uint32_t terrain_most_pages(void);
/* What terrain_hold holds of the client's own memory for each mesh page, and for each chunk held. */
uint32_t terrain_page_bytes(void);
uint32_t terrain_chunk_bytes(void);
/* Colours the world in `content`'s blocks from now on, as once the client holds a server's content. */
void terrain_recolour(TerrainRenderer *renderer, const MorkViewSettings *view, const MorkContent *content);
void terrain_shutdown(TerrainRenderer *renderer);

/* Among the frame's uploads (gpu.h), outside any pass, while a session is held: copies the pages
   the core says changed, keeps the live pages by sector, and tells the core the pages are taken.
   They stay drawn after the session ends. False, after saying why on stderr, when the core gives
   an error or a view the cull was not made for (terrain_cull_take). */
bool terrain_upload(TerrainRenderer *renderer, MorkCore *core);

/* Among the frame's uploads, after any terrain_upload, every frame, session or not: copies to the
   GPU the runs of the live pages `camera` may see in a picture `aspect` times as wide as it is tall,
   and those of the pages of ladders' faces apart (terrain_cull_list). */
void terrain_cull(TerrainRenderer *renderer, const Camera *camera, float aspect);

/* Whether the pages last culled are those `camera` may see in a picture `aspect` times as wide as
   it is tall, which a shot checks: terrain culled for another camera goes missing from the picture. */
bool terrain_culled_for(const TerrainRenderer *renderer, const Camera *camera, float aspect);

/* Inside the world's pass: the pages last culled, under the frame's sky, lit by the carried lights
   `seen` lists from `carried` and the beams `beamed` lists from `beams`. */
void terrain_draw(const TerrainRenderer *renderer, const Camera *camera, float aspect, const SkyUniforms *sky,
                  const CarriedLights *carried, const CarriedUniforms *seen, const BeamLights *beams,
                  const BeamUniforms *beamed);

/* Per-mesh-level (0, 1, 2) counts and chunk-ring distance range over the runs last culled. */
void terrain_level_stats(const TerrainRenderer *renderer, const Camera *camera, TerrainLevelStats out[3]);

#endif
