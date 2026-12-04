#ifndef CHUNK_LIGHT_GPU_H
#define CHUNK_LIGHT_GPU_H

/* The terrain renderer. Chunk meshes live in fixed pages of one storage buffer, handed out from a
   free list, so a remesh replaces a chunk's pages without moving anyone else's. Each frame the
   client culls chunks into a list of visible pages, and each pass draws that list in one call,
   pulling the quads from the pages in the vertex shader. Uploads go through a staging buffer
   copied into the pages, outside passes.

   Positions on the GPU are camera-relative: pages carry integer chunk coordinates and the camera
   its chunk and offset (D-NSOU4ADVCOQXUYOB). */

#include <stdbool.h>
#include <stdint.h>

#include "chunk_light.h"
#include "mat4.h"
#include "sokol_gfx.h"

#define GPU_PAGE_QUADS 32

typedef struct GpuConfig {
    /* The core's chunk pool: meshes are kept per chunk slot. */
    uint32_t chunk_slots;
    uint32_t pages;
    /* Mesh bytes one frame can upload. */
    uint32_t staging_bytes;
    /* The light check's offscreen target. */
    int check_width;
    int check_height;
} GpuConfig;

/* What one frame draws, and from where. */
typedef struct GpuView {
    ClChunkPos camera_chunk;
    Vec3 camera_offset;
    Vec3 forward;
    float fov_y;
    float aspect;
    /* Voxels; the far plane, and the cull distance. */
    float view_distance;
    /* 0..15: how much of the sky light the sky gives now. */
    float sky_level;
    Vec3 sky_colour;
    Vec3 fog_colour;
    /* Voxels; where fog hides everything. */
    float fog_distance;
    bool flashlight;
    ClCone cone;
} GpuView;

typedef enum GpuMeshResult {
    GPU_MESH_OK,
    /* This frame's upload budget is spent: try again next frame. */
    GPU_MESH_STAGING_FULL,
    /* No pages left: the mesh is dropped. */
    GPU_MESH_POOL_FULL,
} GpuMeshResult;

typedef struct GpuStats {
    uint32_t pages_used;
    uint32_t page_high_water;
    uint32_t quads;
    uint32_t visible_pages;
    uint32_t shadow_pages;
    uint32_t chunks_drawn;
} GpuStats;

/* GPU time of one past frame's passes, from timer queries. */
typedef struct GpuTimes {
    /* Whether that frame drew the flashlight's shadow pass. */
    bool shadow;
    double shadow_us;
    double main_us;
} GpuTimes;

void gpu_init(const GpuConfig *config);
void gpu_shutdown(void);

/* Replaces the mesh of chunk `slot` at `pos` with `quads` quads (four vertices each); a mesh of
   no quads frees the slot's pages. */
GpuMeshResult gpu_set_mesh(uint32_t slot, ClChunkPos pos, const ClVertex *vertices, uint32_t quads);

/* Culls into this frame's page lists. Before gpu_flush. */
void gpu_cull(const GpuView *view);
/* Copies the staged meshes, page table and page lists to the GPU. Outside any pass. */
void gpu_flush(void);
/* The flashlight's shadow pass, if on, then the camera pass into `swapchain`. */
void gpu_render(const GpuView *view, sg_swapchain swapchain);
/* The camera pass into the offscreen check target, read back: per pixel, `levels` gets the
   drawn light level and its sky, block and flashlight parts, `points` the camera-relative point
   whose light that is and its face (+1, so 0 is no geometry). Each holds width*height*4 floats,
   bottom row first. */
void gpu_render_check(const GpuView *view, float *levels, float *points);

GpuStats gpu_stats(void);
/* The newest frame whose GPU times are in; false until one is. */
bool gpu_times(GpuTimes *out);

#endif
