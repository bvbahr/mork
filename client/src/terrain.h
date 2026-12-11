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

/* Draws the terrain the session holds in one draw (D-ZS43UVPNS5JBWJAV). The GPU mirrors the core's
   mesh pages one to one in storage buffers, quads and headers alike, copying only the pages the
   core says changed. Each frame the client lists the runs of the live pages whose chunk the camera
   may see and that hold a face that may point at it, from its own copy of the live list and the
   headers, so the terrain last uploaded is still culled for a moving camera once the session has
   ended. What terrain costs the GPU follows the slots it lists, which is why it lists runs rather
   than pages, and the fragments it shades, which is why it lists the nearest pages first. The
   vertex shader makes each quad's four vertices from its packed words, placed relative to the
   camera's chunk, so precision never falls off with distance from the world's origin; a page's
   slots past its quad count draw nothing. GL only for now: the shaders are GLSL
   4.3, which storage buffers need. */

/* How the world is lit, coloured and fogged, from content: the fragment stage's uniforms but the
   sky's (`SkyUniforms`), laid out as it takes them. */
typedef struct TerrainLight {
    /* Where the fog starts and where it hides everything, in metres. */
    float fog[4];
    /* The light curve, an occluded corner's share in its own slot. */
    LightCurve curve;
    /* Each face's share, by face; two vec4s. */
    float faces[8];
    /* Each block kind's colour, in linear terms. */
    float colours[MORK_BLOCK_KINDS][4];
} TerrainLight;

/* How many rings of chunks around the camera's own culling orders the pages by: ring n holds the
   chunks n chunks from the camera's along the axis they are farthest along. They reach as far as
   the fog can end, the world's height at most, past which every face is fogged and its order hides
   nothing worth shading; pages farther still, which the frustum's corners and the held ring can
   reach, share the last ring and lose only their order among themselves. */
enum { TERRAIN_RINGS = MORK_WORLD_HEIGHT_METRES / MORK_CHUNK_EDGE_METRES + 1 };

/* A page the camera may see: its ring, and the facings of the faces in its chunk that may point at
   the camera. */
typedef struct TerrainSeenPage {
    uint32_t page;
    uint32_t ring;
    uint32_t facing;
} TerrainSeenPage;

typedef struct TerrainRenderer {
    uint32_t page_count;
    /* The GPU's copies, which the draw reads, and the staging buffers each frame's changes are
       written to and copied from. */
    sg_buffer quads;
    sg_buffer headers;
    sg_buffer drawn;
    sg_buffer quads_staging;
    sg_buffer headers_staging;
    sg_buffer drawn_staging;
    sg_view quads_view;
    sg_view headers_view;
    sg_view drawn_view;
    sg_pipeline pipeline;
    /* The live pages and every page's header, as last uploaded, which culling reads. */
    uint32_t *live_pages;
    uint32_t live_count;
    int32_t *page_headers;
    /* The pages the camera may see, as last culled, in the live list's order, and their places in
       that list in order of ring, nearest first. */
    TerrainSeenPage *seen_pages;
    uint32_t *seen_order;
    /* The runs drawn, as last culled, each a page's number times its runs plus the run's, how many,
       and for which camera and picture. */
    uint32_t *drawn_runs;
    uint32_t drawn_count;
    Camera culled_for;
    float culled_aspect;
    /* The frame's changed pages, sorted so neighbours copy as one. */
    uint32_t *changed;
    TerrainLight light;
} TerrainRenderer;

/* Whether the graphics backend in use is one the terrain has shaders for. */
bool terrain_supported(void);

/* Makes room on the GPU for a session's `page_count` pages, drawn as `view` says in the colours of
   `content`'s blocks, and as `check` says for the light check. False, after saying why on stderr,
   when the GPU cannot hold them or refuses. */
bool terrain_init(TerrainRenderer *renderer, uint32_t page_count, const MorkViewSettings *view,
                  const MorkContent *content, LightCheckShading check);
/* Colours the world in `content`'s blocks from now on, as once the client holds a server's content. */
void terrain_recolour(TerrainRenderer *renderer, const MorkViewSettings *view, const MorkContent *content);
void terrain_shutdown(TerrainRenderer *renderer);

/* Among the frame's uploads (gpu.h), outside any pass, while a session is held: copies the pages
   the core says changed, keeps the live list, and tells the core the pages are taken. They stay
   drawn after the session ends. False, after saying why on stderr, when the core gives an error. */
bool terrain_upload(TerrainRenderer *renderer, MorkCore *core);

/* Among the frame's uploads, after any terrain_upload, every frame, session or not: copies the list
   of the live pages `camera` may see in a picture `aspect` times as wide as it is tall. */
void terrain_cull(TerrainRenderer *renderer, const Camera *camera, float aspect);

/* Whether the pages last culled are those `camera` may see in a picture `aspect` times as wide as
   it is tall, which a shot checks: terrain culled for another camera goes missing from the picture. */
bool terrain_culled_for(const TerrainRenderer *renderer, const Camera *camera, float aspect);

/* Inside the world's pass: the pages last culled, under the frame's sky, lit by the carried lights
   `seen` lists from `carried` and the beams `beamed` lists from `beams`. */
void terrain_draw(const TerrainRenderer *renderer, const Camera *camera, float aspect, const SkyUniforms *sky,
                  const CarriedLights *carried, const CarriedUniforms *seen, const BeamLights *beams,
                  const BeamUniforms *beamed);

#endif
