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
   listed: the rest is drawn by a pipeline that never discards (terrain.c). The pages of chunks with
   cracked blocks are drawn in a third, by a pipeline that draws cracks, only when any is listed, and
   buildings' trim in a fourth, whose pages hold triangles in place of quads, that of chunks with cracks
   in a fifth. The
   GPU mirrors the core's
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
} TerrainLight;

/* The colours of the blocks. */
typedef struct TerrainPaint {
    /* Each block kind's colour, in linear terms. */
    float colours[MORK_BLOCK_KINDS][4];
    /* Each block kind's dirt colour in linear terms, and its tone spread in w. */
    float dirts[MORK_BLOCK_KINDS][4];
} TerrainPaint;

/* How cracks are drawn (MorkCrackLook), laid out as the fragment stage of their pipelines takes it:
   the colour, in linear terms, and each stage's opacity, half line width in voxels and density. */
typedef struct TerrainCracks {
    float colour[4];
    float stages[MORK_CRACK_STAGES][4];
} TerrainCracks;

/* The colours of buildings' trim, by number, in linear terms. */
typedef struct TerrainTrim {
    float colours[MORK_TRIM_COLOURS][4];
} TerrainTrim;

/* What a frame's draw drew of cracks: the runs drawn by their pipelines apart from the ladders', and
   the chunks with cracks it drew runs of. The cracked blocks in the grids are told whether or not a
   run was drawn, a ladder's crack showing nowhere else. */
typedef struct TerrainCracked {
    uint32_t runs;
    uint32_t chunks;
    uint32_t cracks;
} TerrainCracked;

/* The fewest and the most of each that a run's counted frames drew, by which a run that times cracks
   says that it drew them in every frame, and one that times terrain without them that it drew none. */
typedef struct TerrainCrackedSpread {
    uint64_t frames;
    TerrainCracked fewest;
    TerrainCracked most;
} TerrainCrackedSpread;

/* Counts a frame that drew `drawn` into `spread`. */
void terrain_cracked_count(TerrainCrackedSpread *spread, TerrainCracked drawn);
/* Prints `cracks: <fewest> to <most> runs, <fewest> to <most> chunks, <fewest> to <most> cracks drawn
   over <frames> frames`, when any frame was counted. */
void terrain_cracked_report(const TerrainCrackedSpread *spread);

/* The GPU buffers the mirror holds: quads, headers, drawn runs, drawn cracked runs, drawn ladder runs,
   drawn trim runs, drawn cracked trim runs and the grids of cracks, each with its staging buffer. */
constexpr int TERRAIN_GPU_BUFFERS = 16;

typedef struct TerrainRenderer {
    /* The GPU's copies, which the draw reads, and the staging buffers each frame's changes are
       written to and copied from. */
    sg_buffer quads;
    sg_buffer headers;
    sg_buffer drawn;
    sg_buffer cracked_drawn;
    sg_buffer ladder_drawn;
    sg_buffer trim_drawn;
    sg_buffer cracked_trim_drawn;
    sg_buffer crack_grids;
    sg_buffer quads_staging;
    sg_buffer headers_staging;
    sg_buffer drawn_staging;
    sg_buffer cracked_drawn_staging;
    sg_buffer ladder_drawn_staging;
    sg_buffer trim_drawn_staging;
    sg_buffer cracked_trim_drawn_staging;
    sg_buffer crack_grids_staging;
    sg_view quads_view;
    sg_view headers_view;
    sg_view drawn_view;
    sg_view cracked_drawn_view;
    sg_view ladder_drawn_view;
    sg_view trim_drawn_view;
    sg_view cracked_trim_drawn_view;
    sg_view crack_grids_view;
    /* The pipeline of every page but those of chunks with cracks and of ladders' faces or trim, and theirs. */
    sg_pipeline pipeline;
    sg_pipeline cracked_pipeline;
    sg_pipeline ladder_pipeline;
    sg_pipeline trim_pipeline;
    sg_pipeline cracked_trim_pipeline;
    /* The cracks as the core last filled them, and each grid as last copied to the GPU, which holds
       none of them while `grids_fresh`. */
    MorkCrackGrids cracks;
    uint32_t grids_sent[MORK_CRACK_GRIDS][MORK_CRACK_GRID_WORDS];
    bool grids_fresh;
    TerrainCracks crack_look;
    /* The cracks' lines (crack_pattern.h), made once for the look. */
    sg_image crack_faces;
    sg_view crack_faces_view;
    sg_sampler crack_sampler;
    /* The live pages and headers as last uploaded, and the runs drawn as last culled; and for
       which camera and picture they were culled. */
    TerrainCull cull;
    Camera culled_for;
    float culled_aspect;
    /* The frame's changed pages, sorted so neighbours copy as one. */
    uint32_t *changed;
    TerrainLight light;
    TerrainPaint paint;
    TerrainTrim trim;
} TerrainRenderer;

/* Makes what draws terrain whatever a session's size, drawn as `view` says in the colours of `content`'s
   blocks, its cracks as `cracks` says, and as `check` says for the light check; it holds no pages yet.
   False, after saying why on stderr, when the GPU refuses. */
bool terrain_init(TerrainRenderer *renderer, const MorkViewSettings *view, const MorkContent *content,
                  const MorkCrackLook *cracks, LightCheckShading check);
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
   the core says changed, keeps the live pages by sector, and tells the core the pages are taken;
   and copies the grids of cracks that changed. They stay drawn after the session ends. False, after saying why on stderr, when the core gives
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
   `seen` lists from `carried` and the beams `beamed` lists from `beams`; says what it drew of
   cracks. `shade` is null but where the shaders were made to take it (daylight.h). */
TerrainCracked terrain_draw(const TerrainRenderer *renderer, const Camera *camera, float aspect,
                            const SkyUniforms *sky, const CarriedLights *carried, const CarriedUniforms *seen,
                            const BeamLights *beams, const BeamUniforms *beamed, const ShadeUniforms *shade);

#endif
