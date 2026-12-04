#include "gpu.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* Timer queries and the check target's readback are GL calls past sokol_gfx, the backend the
   client uses on Linux. */
#define GL_GLEXT_PROTOTYPES
#include <GL/gl.h>
#include <GL/glext.h>

#define PAGE_VERTICES (GPU_PAGE_QUADS * 4)
#define PAGE_BYTES (PAGE_VERTICES * (uint32_t)sizeof(ClVertex))
#define NO_PAGE UINT32_MAX
#define SHADOW_SIZE 1024
#define QUERY_FRAMES 4
#define NEAR_PLANE 0.05f
/* The shader's soft edge past the sim's cone, in cosine; the shadow frustum covers it. */
#define CONE_SOFT_EDGE 0.04f

static const char terrain_glsl[] = {
#embed "shaders/terrain.glsl"
    , 0
};

/* Content: albedo per core block id (ClBlock order), and whether the block glows. */
static const float BLOCK_LOOKS[16][4] = {
    { 0.0f, 0.0f, 0.0f, 0.0f },     /* air */
    { 0.42f, 0.42f, 0.44f, 0.0f },  /* stone */
    { 0.40f, 0.28f, 0.18f, 0.0f },  /* dirt */
    { 0.30f, 0.52f, 0.20f, 0.0f },  /* grass */
    { 0.55f, 0.26f, 0.20f, 0.0f },  /* brick */
    { 0.62f, 0.62f, 0.60f, 0.0f },  /* concrete */
    { 0.55f, 0.75f, 0.85f, 0.0f },  /* glass */
    { 0.40f, 1.00f, 0.50f, 1.0f },  /* glowstick */
    { 1.00f, 0.90f, 0.60f, 1.0f },  /* lamp */
};

typedef struct VsParams {
    Mat4 view_proj;
    int32_t camera_chunk[4];
    float camera_offset[4];
} VsParams;

typedef struct FsParams {
    Mat4 light_view_proj;
    float sky[4];
    float fog[4];
    float cone_origin[4];
    float cone_dir[4];
    float params[4];
    float looks[16][4];
} FsParams;

typedef struct Copy {
    uint32_t src;
    uint32_t dst;
    uint32_t size;
    sg_buffer buffer;
} Copy;

static struct {
    GpuConfig config;

    /* Pages: a free stack, each page's successor in its chunk's chain, the page table. */
    uint32_t *free_pages;
    uint32_t free_count;
    uint32_t *next_page;
    int32_t *table;
    uint32_t table_lo, table_hi;
    uint32_t high_water;
    uint32_t quads;

    /* Per chunk slot: first page, position, quad count. */
    uint32_t *slot_head;
    ClChunkPos *slot_pos;
    uint32_t *slot_quads;

    /* Staging: bytes written this frame, then copied into place by gpu_flush. */
    uint8_t *staging;
    uint32_t staging_capacity;
    uint32_t staging_used;
    uint32_t mesh_bytes;
    Copy *copies;
    uint32_t copy_count;
    uint32_t copy_capacity;

    /* This frame's visible pages: the camera pass's, then the shadow pass's. */
    uint32_t *visible;
    uint32_t visible_count;
    uint32_t shadow_count;
    uint32_t chunks_drawn;
    Mat4 view_proj;
    Mat4 light_view_proj;
    Vec3 cone_origin;

    sg_buffer vertex_buffer, page_buffer, visible_buffer, staging_buffer;
    sg_view vertex_view, page_view, visible_view;
    sg_image shadow_image;
    sg_view shadow_attachment, shadow_texture;
    sg_sampler shadow_sampler;
    sg_shader terrain_shader, shadow_shader;
    sg_pipeline terrain_pipeline, check_pipeline, shadow_pipeline;
    sg_image check_colour, check_point, check_depth;
    sg_view check_colour_attachment, check_point_attachment, check_depth_attachment;

    GLuint queries[QUERY_FRAMES][2];
    bool query_shadow[QUERY_FRAMES];
    uint64_t frame;
    GpuTimes times;
    bool times_valid;
} gpu;

static char *shader_source(const char *stage)
{
    const char *head = "#version 430\n#define ";
    size_t length = strlen(head) + strlen(stage) + 1 + sizeof terrain_glsl;
    char *source = malloc(length);
    if (source == NULL) {
        abort();
    }
    snprintf(source, length, "%s%s\n%s", head, stage, terrain_glsl);
    return source;
}

static sg_shader make_terrain_shader(void)
{
    char *vs = shader_source("VERTEX");
    char *fs = shader_source("FRAGMENT");
    sg_shader shader = sg_make_shader(&(sg_shader_desc){
        .vertex_func.source = vs,
        .fragment_func.source = fs,
        .uniform_blocks[0] = {
            .stage = SG_SHADERSTAGE_VERTEX,
            .size = sizeof(VsParams),
            .layout = SG_UNIFORMLAYOUT_STD140,
            .glsl_uniforms = {
                { .type = SG_UNIFORMTYPE_MAT4, .glsl_name = "view_proj" },
                { .type = SG_UNIFORMTYPE_INT4, .glsl_name = "camera_chunk" },
                { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "camera_offset" },
            },
        },
        .uniform_blocks[1] = {
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .size = sizeof(FsParams),
            .layout = SG_UNIFORMLAYOUT_STD140,
            .glsl_uniforms = {
                { .type = SG_UNIFORMTYPE_MAT4, .glsl_name = "light_view_proj" },
                { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "sky" },
                { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "fog" },
                { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "cone_origin" },
                { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "cone_dir" },
                { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "params" },
                { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = 16, .glsl_name = "looks" },
            },
        },
        .views[0].storage_buffer = { .stage = SG_SHADERSTAGE_VERTEX, .readonly = true, .glsl_binding_n = 0 },
        .views[1].storage_buffer = { .stage = SG_SHADERSTAGE_VERTEX, .readonly = true, .glsl_binding_n = 1 },
        .views[2].storage_buffer = { .stage = SG_SHADERSTAGE_VERTEX, .readonly = true, .glsl_binding_n = 2 },
        .views[3].texture = {
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .image_type = SG_IMAGETYPE_2D,
            .sample_type = SG_IMAGESAMPLETYPE_DEPTH,
        },
        .samplers[0] = { .stage = SG_SHADERSTAGE_FRAGMENT, .sampler_type = SG_SAMPLERTYPE_COMPARISON },
        .texture_sampler_pairs[0] = {
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .view_slot = 3,
            .sampler_slot = 0,
            .glsl_name = "shadow_map",
        },
        .label = "terrain",
    });
    free(vs);
    free(fs);
    return shader;
}

static sg_shader make_shadow_shader(void)
{
    char *vs = shader_source("SHADOW_VERTEX");
    char *fs = shader_source("SHADOW_FRAGMENT");
    sg_shader shader = sg_make_shader(&(sg_shader_desc){
        .vertex_func.source = vs,
        .fragment_func.source = fs,
        .uniform_blocks[0] = {
            .stage = SG_SHADERSTAGE_VERTEX,
            .size = sizeof(VsParams),
            .layout = SG_UNIFORMLAYOUT_STD140,
            .glsl_uniforms = {
                { .type = SG_UNIFORMTYPE_MAT4, .glsl_name = "view_proj" },
                { .type = SG_UNIFORMTYPE_INT4, .glsl_name = "camera_chunk" },
                { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "camera_offset" },
            },
        },
        .views[0].storage_buffer = { .stage = SG_SHADERSTAGE_VERTEX, .readonly = true, .glsl_binding_n = 0 },
        .views[1].storage_buffer = { .stage = SG_SHADERSTAGE_VERTEX, .readonly = true, .glsl_binding_n = 1 },
        .views[2].storage_buffer = { .stage = SG_SHADERSTAGE_VERTEX, .readonly = true, .glsl_binding_n = 2 },
        .label = "shadow",
    });
    free(vs);
    free(fs);
    return shader;
}

static void *checked_calloc(size_t count, size_t size)
{
    void *p = calloc(count, size);
    if (p == NULL) {
        fprintf(stderr, "gpu: out of memory\n");
        abort();
    }
    return p;
}

static sg_buffer make_storage(uint32_t bytes, const char *label)
{
    return sg_make_buffer(&(sg_buffer_desc){
        .usage = { .storage_buffer = true, .copy_dst = true },
        .size = bytes,
        .label = label,
    });
}

static sg_image make_target(sg_pixel_format format, int width, int height, bool depth, const char *label)
{
    return sg_make_image(&(sg_image_desc){
        .usage = { .color_attachment = !depth, .depth_stencil_attachment = depth },
        .width = width,
        .height = height,
        .pixel_format = format,
        .sample_count = 1,
        .label = label,
    });
}

void gpu_init(const GpuConfig *config)
{
    gpu.config = *config;
    uint32_t pages = config->pages;
    gpu.free_pages = checked_calloc(pages, sizeof(uint32_t));
    gpu.next_page = checked_calloc(pages, sizeof(uint32_t));
    gpu.table = checked_calloc((size_t)pages * 4, sizeof(int32_t));
    /* Popped lowest first, so the pages in use stay packed at the front. */
    for (uint32_t i = 0; i < pages; i++) {
        gpu.free_pages[i] = pages - 1 - i;
    }
    gpu.free_count = pages;
    gpu.table_lo = 0;
    gpu.table_hi = pages;

    uint32_t slots = config->chunk_slots;
    gpu.slot_head = checked_calloc(slots, sizeof(uint32_t));
    gpu.slot_pos = checked_calloc(slots, sizeof(ClChunkPos));
    gpu.slot_quads = checked_calloc(slots, sizeof(uint32_t));
    for (uint32_t s = 0; s < slots; s++) {
        gpu.slot_head[s] = NO_PAGE;
    }

    /* Room for the meshes, the whole page table and both page lists. */
    uint32_t visible_bytes = 2 * pages * (uint32_t)sizeof(uint32_t);
    gpu.staging_capacity = config->staging_bytes + pages * 16 + visible_bytes;
    gpu.staging = checked_calloc(gpu.staging_capacity, 1);
    gpu.copy_capacity = config->staging_bytes / PAGE_BYTES + pages + 8;
    gpu.copies = checked_calloc(gpu.copy_capacity, sizeof(Copy));
    gpu.visible = checked_calloc(2 * (size_t)pages, sizeof(uint32_t));

    gpu.vertex_buffer = make_storage(pages * PAGE_BYTES, "pages: vertices");
    gpu.page_buffer = make_storage(pages * 16, "pages: table");
    gpu.visible_buffer = make_storage(visible_bytes, "pages: visible");
    gpu.staging_buffer = sg_make_buffer(&(sg_buffer_desc){
        .usage = { .staging_buffer = true, .write_transient = true, .copy_src = true },
        .size = gpu.staging_capacity,
        .label = "staging",
    });
    gpu.vertex_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = gpu.vertex_buffer });
    gpu.page_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = gpu.page_buffer });
    gpu.visible_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = gpu.visible_buffer });

    gpu.shadow_image = make_target(SG_PIXELFORMAT_DEPTH, SHADOW_SIZE, SHADOW_SIZE, true, "shadow map");
    gpu.shadow_attachment = sg_make_view(&(sg_view_desc){ .depth_stencil_attachment.image = gpu.shadow_image });
    gpu.shadow_texture = sg_make_view(&(sg_view_desc){ .texture.image = gpu.shadow_image });
    gpu.shadow_sampler = sg_make_sampler(&(sg_sampler_desc){
        .min_filter = SG_FILTER_NEAREST,
        .mag_filter = SG_FILTER_NEAREST,
        .wrap_u = SG_WRAP_CLAMP_TO_EDGE,
        .wrap_v = SG_WRAP_CLAMP_TO_EDGE,
        .compare = SG_COMPAREFUNC_LESS_EQUAL,
        .label = "shadow sampler",
    });

    gpu.terrain_shader = make_terrain_shader();
    gpu.shadow_shader = make_shadow_shader();
    sg_pipeline_desc terrain = {
        .shader = gpu.terrain_shader,
        .face_winding = SG_FACEWINDING_CCW,
        .cull_mode = SG_CULLMODE_BACK,
        .depth = { .compare = SG_COMPAREFUNC_LESS_EQUAL, .write_enabled = true },
        .label = "terrain",
    };
    gpu.terrain_pipeline = sg_make_pipeline(&terrain);
    sg_pipeline_desc check = terrain;
    check.color_count = 2;
    check.colors[0].pixel_format = SG_PIXELFORMAT_RGBA32F;
    check.colors[1].pixel_format = SG_PIXELFORMAT_RGBA32F;
    check.depth.pixel_format = SG_PIXELFORMAT_DEPTH;
    check.sample_count = 1;
    check.label = "light check";
    gpu.check_pipeline = sg_make_pipeline(&check);
    gpu.shadow_pipeline = sg_make_pipeline(&(sg_pipeline_desc){
        .shader = gpu.shadow_shader,
        .color_count = 0,
        .cull_mode = SG_CULLMODE_NONE,
        .depth = { .pixel_format = SG_PIXELFORMAT_DEPTH, .compare = SG_COMPAREFUNC_LESS_EQUAL, .write_enabled = true },
        .sample_count = 1,
        .label = "shadow",
    });

    int w = config->check_width, h = config->check_height;
    gpu.check_colour = make_target(SG_PIXELFORMAT_RGBA32F, w, h, false, "check: levels");
    gpu.check_point = make_target(SG_PIXELFORMAT_RGBA32F, w, h, false, "check: points");
    gpu.check_depth = make_target(SG_PIXELFORMAT_DEPTH, w, h, true, "check: depth");
    gpu.check_colour_attachment = sg_make_view(&(sg_view_desc){ .color_attachment.image = gpu.check_colour });
    gpu.check_point_attachment = sg_make_view(&(sg_view_desc){ .color_attachment.image = gpu.check_point });
    gpu.check_depth_attachment = sg_make_view(&(sg_view_desc){ .depth_stencil_attachment.image = gpu.check_depth });

    glGenQueries(QUERY_FRAMES * 2, &gpu.queries[0][0]);
}

void gpu_shutdown(void)
{
    glDeleteQueries(QUERY_FRAMES * 2, &gpu.queries[0][0]);
    free(gpu.free_pages);
    free(gpu.next_page);
    free(gpu.table);
    free(gpu.slot_head);
    free(gpu.slot_pos);
    free(gpu.slot_quads);
    free(gpu.staging);
    free(gpu.copies);
    free(gpu.visible);
}

static void table_set(uint32_t page, ClChunkPos pos, uint32_t quads)
{
    int32_t *entry = &gpu.table[page * 4];
    entry[0] = pos.x;
    entry[1] = pos.y;
    entry[2] = pos.z;
    entry[3] = (int32_t)quads;
    gpu.table_lo = page < gpu.table_lo ? page : gpu.table_lo;
    gpu.table_hi = page + 1 > gpu.table_hi ? page + 1 : gpu.table_hi;
}

static void add_copy(sg_buffer buffer, uint32_t src, uint32_t dst, uint32_t size)
{
    if (gpu.copy_count > 0) {
        Copy *last = &gpu.copies[gpu.copy_count - 1];
        /* Pages handed out in a row upload as one copy. */
        if (last->buffer.id == buffer.id && last->src + last->size == src && last->dst + last->size == dst) {
            last->size += size;
            return;
        }
    }
    if (gpu.copy_count == gpu.copy_capacity) {
        fprintf(stderr, "gpu: copy list full\n");
        abort();
    }
    gpu.copies[gpu.copy_count++] = (Copy){ .src = src, .dst = dst, .size = size, .buffer = buffer };
}

static void free_slot_pages(uint32_t slot)
{
    for (uint32_t page = gpu.slot_head[slot]; page != NO_PAGE;) {
        uint32_t next = gpu.next_page[page];
        table_set(page, (ClChunkPos){ 0 }, 0);
        gpu.free_pages[gpu.free_count++] = page;
        page = next;
    }
    gpu.slot_head[slot] = NO_PAGE;
    gpu.quads -= gpu.slot_quads[slot];
    gpu.slot_quads[slot] = 0;
}

GpuMeshResult gpu_set_mesh(uint32_t slot, ClChunkPos pos, const ClVertex *vertices, uint32_t quads)
{
    uint32_t pages = (quads + GPU_PAGE_QUADS - 1) / GPU_PAGE_QUADS;
    uint32_t bytes = quads * 4 * (uint32_t)sizeof(ClVertex);
    if (gpu.mesh_bytes + bytes > gpu.config.staging_bytes) {
        return GPU_MESH_STAGING_FULL;
    }
    uint32_t held = 0;
    for (uint32_t page = gpu.slot_head[slot]; page != NO_PAGE; page = gpu.next_page[page]) {
        held++;
    }
    if (pages > gpu.free_count + held) {
        free_slot_pages(slot);
        return GPU_MESH_POOL_FULL;
    }
    free_slot_pages(slot);
    gpu.slot_pos[slot] = pos;
    gpu.slot_quads[slot] = quads;
    gpu.quads += quads;
    gpu.mesh_bytes += bytes;
    uint32_t *link = &gpu.slot_head[slot];
    for (uint32_t k = 0; k < pages; k++) {
        uint32_t page = gpu.free_pages[--gpu.free_count];
        *link = page;
        link = &gpu.next_page[page];
        uint32_t in_page = quads - k * GPU_PAGE_QUADS < GPU_PAGE_QUADS ? quads - k * GPU_PAGE_QUADS : GPU_PAGE_QUADS;
        uint32_t size = in_page * 4 * (uint32_t)sizeof(ClVertex);
        memcpy(gpu.staging + gpu.staging_used, vertices + (size_t)k * PAGE_VERTICES, size);
        add_copy(gpu.vertex_buffer, gpu.staging_used, page * PAGE_BYTES, size);
        gpu.staging_used += size;
        table_set(page, pos, in_page);
        gpu.high_water = page + 1 > gpu.high_water ? page + 1 : gpu.high_water;
    }
    *link = NO_PAGE;
    return GPU_MESH_OK;
}

static Vec3 camera_relative(const GpuView *view, ClWorldPos p)
{
    ClVec3 r = cl_pos_relative_to(p, view->camera_chunk);
    return vec3_sub((Vec3){ r.x, r.y, r.z }, view->camera_offset);
}

/* Appends the pages of every chunk whose box `view_proj` may see; returns how many, and the
   chunks in `chunks`. */
static uint32_t list_pages(const GpuView *view, Mat4 view_proj, uint32_t *out, uint32_t *chunks)
{
    uint32_t count = 0;
    *chunks = 0;
    for (uint32_t s = 0; s < gpu.config.chunk_slots; s++) {
        if (gpu.slot_head[s] == NO_PAGE) {
            continue;
        }
        ClChunkPos c = gpu.slot_pos[s];
        Vec3 lo = vec3_sub((Vec3){ (float)((c.x - view->camera_chunk.x) * CL_EDGE),
                                   (float)((c.y - view->camera_chunk.y) * CL_EDGE),
                                   (float)((c.z - view->camera_chunk.z) * CL_EDGE) },
                           view->camera_offset);
        Vec3 hi = vec3_add(lo, (Vec3){ CL_EDGE, CL_EDGE, CL_EDGE });
        if (!mat4_box_visible(view_proj, lo, hi)) {
            continue;
        }
        for (uint32_t page = gpu.slot_head[s]; page != NO_PAGE; page = gpu.next_page[page]) {
            out[count++] = page;
        }
        (*chunks)++;
    }
    return count;
}

void gpu_cull(const GpuView *view)
{
    Mat4 proj = mat4_perspective(view->fov_y, view->aspect, NEAR_PLANE, view->view_distance);
    gpu.view_proj = mat4_mul(proj, mat4_look((Vec3){ 0 }, view->forward));
    gpu.visible_count = list_pages(view, gpu.view_proj, gpu.visible, &gpu.chunks_drawn);
    gpu.shadow_count = 0;
    if (view->flashlight) {
        gpu.cone_origin = camera_relative(view, view->cone.origin);
        ClVec3 d = view->cone.direction;
        float half = acosf(view->cone.cos_half_angle - CONE_SOFT_EDGE) + 0.02f;
        Mat4 light_proj = mat4_perspective(2.0f * half, 1.0f, NEAR_PLANE, view->cone.range);
        gpu.light_view_proj = mat4_mul(light_proj, mat4_look(gpu.cone_origin, (Vec3){ d.x, d.y, d.z }));
        uint32_t shadow_chunks;
        gpu.shadow_count = list_pages(view, gpu.light_view_proj, gpu.visible + gpu.visible_count, &shadow_chunks);
    }
    uint32_t bytes = (gpu.visible_count + gpu.shadow_count) * (uint32_t)sizeof(uint32_t);
    if (bytes > 0) {
        memcpy(gpu.staging + gpu.staging_used, gpu.visible, bytes);
        add_copy(gpu.visible_buffer, gpu.staging_used, 0, bytes);
        gpu.staging_used += bytes;
    }
}

void gpu_flush(void)
{
    if (gpu.table_hi > gpu.table_lo) {
        uint32_t bytes = (gpu.table_hi - gpu.table_lo) * 16;
        memcpy(gpu.staging + gpu.staging_used, gpu.table + gpu.table_lo * 4, bytes);
        add_copy(gpu.page_buffer, gpu.staging_used, gpu.table_lo * 16, bytes);
        gpu.staging_used += bytes;
        gpu.table_lo = gpu.config.pages;
        gpu.table_hi = 0;
    }
    if (gpu.copy_count > 0) {
        sg_write_buffer_transient(&(sg_write_buffer_desc){
            .src.data = { .ptr = gpu.staging, .size = gpu.staging_used },
            .dst.buffer = gpu.staging_buffer,
        });
        for (uint32_t i = 0; i < gpu.copy_count; i++) {
            const Copy *c = &gpu.copies[i];
            sg_copy_buffer_to_buffer(&(sg_copy_buffer_to_buffer_desc){
                .src = { .buffer = gpu.staging_buffer, .offset = c->src },
                .dst = { .buffer = c->buffer, .offset = c->dst },
                .size = c->size,
            });
        }
    }
    gpu.copy_count = 0;
    gpu.staging_used = 0;
    gpu.mesh_bytes = 0;
}

/* The pages, and the flashlight's shadow map where the pass reads it. */
static sg_bindings bindings(bool shadow_map)
{
    sg_bindings b = {
        .views[0] = gpu.vertex_view,
        .views[1] = gpu.page_view,
        .views[2] = gpu.visible_view,
    };
    if (shadow_map) {
        b.views[3] = gpu.shadow_texture;
        b.samplers[0] = gpu.shadow_sampler;
    }
    return b;
}

static VsParams vs_params(const GpuView *view, Mat4 view_proj, uint32_t list_start)
{
    return (VsParams){
        .view_proj = view_proj,
        .camera_chunk = { view->camera_chunk.x, view->camera_chunk.y, view->camera_chunk.z, 0 },
        .camera_offset = { view->camera_offset.x, view->camera_offset.y, view->camera_offset.z, (float)list_start },
    };
}

static FsParams fs_params(const GpuView *view, bool check)
{
    FsParams p = {
        .light_view_proj = gpu.light_view_proj,
        .sky = { view->sky_colour.x, view->sky_colour.y, view->sky_colour.z, view->sky_level },
        .fog = { view->fog_colour.x, view->fog_colour.y, view->fog_colour.z, view->fog_distance },
        .cone_origin = { gpu.cone_origin.x, gpu.cone_origin.y, gpu.cone_origin.z, view->cone.range },
        .cone_dir = { view->cone.direction.x, view->cone.direction.y, view->cone.direction.z, view->cone.cos_half_angle },
        .params = { view->flashlight ? (float)view->cone.level : 0.0f, 1.0f / SHADOW_SIZE, check ? 1.0f : 0.0f, 0.0f },
    };
    memcpy(p.looks, BLOCK_LOOKS, sizeof BLOCK_LOOKS);
    return p;
}

static void draw_list(uint32_t pages)
{
    if (pages > 0) {
        sg_draw(0, (int)(pages * GPU_PAGE_QUADS * 6), 1);
    }
}

static void shadow_pass(const GpuView *view)
{
    sg_begin_pass(&(sg_pass){
        .action.depth = { .load_action = SG_LOADACTION_CLEAR, .clear_value = 1.0f },
        .attachments.depth_stencil = gpu.shadow_attachment,
        .label = "shadow",
    });
    sg_apply_pipeline(gpu.shadow_pipeline);
    sg_bindings b = bindings(false);
    sg_apply_bindings(&b);
    VsParams vs = vs_params(view, gpu.light_view_proj, gpu.visible_count);
    sg_apply_uniforms(0, &SG_RANGE(vs));
    draw_list(gpu.shadow_count);
    sg_end_pass();
}

static void terrain_draw(const GpuView *view, sg_pipeline pipeline, bool check)
{
    sg_apply_pipeline(pipeline);
    sg_bindings b = bindings(true);
    sg_apply_bindings(&b);
    VsParams vs = vs_params(view, gpu.view_proj, 0);
    FsParams fs = fs_params(view, check);
    sg_apply_uniforms(0, &SG_RANGE(vs));
    sg_apply_uniforms(1, &SG_RANGE(fs));
    draw_list(gpu.visible_count);
}

static void collect_times(void)
{
    uint32_t ring = (uint32_t)(gpu.frame % QUERY_FRAMES);
    if (gpu.frame < QUERY_FRAMES) {
        return;
    }
    /* The frame that used this ring entry is QUERY_FRAMES old, so its queries are done. */
    GLuint64 main_ns = 0, shadow_ns = 0;
    glGetQueryObjectui64v(gpu.queries[ring][1], GL_QUERY_RESULT, &main_ns);
    if (gpu.query_shadow[ring]) {
        glGetQueryObjectui64v(gpu.queries[ring][0], GL_QUERY_RESULT, &shadow_ns);
    }
    gpu.times = (GpuTimes){
        .shadow = gpu.query_shadow[ring],
        .shadow_us = (double)shadow_ns / 1e3,
        .main_us = (double)main_ns / 1e3,
    };
    gpu.times_valid = true;
}

void gpu_render(const GpuView *view, sg_swapchain swapchain)
{
    collect_times();
    uint32_t ring = (uint32_t)(gpu.frame % QUERY_FRAMES);
    gpu.query_shadow[ring] = view->flashlight;
    if (view->flashlight) {
        glBeginQuery(GL_TIME_ELAPSED, gpu.queries[ring][0]);
        shadow_pass(view);
        glEndQuery(GL_TIME_ELAPSED);
    }
    glBeginQuery(GL_TIME_ELAPSED, gpu.queries[ring][1]);
    sg_begin_pass(&(sg_pass){
        .action = {
            .colors[0] = {
                .load_action = SG_LOADACTION_CLEAR,
                .clear_value = { powf(view->fog_colour.x, 1 / 2.2f), powf(view->fog_colour.y, 1 / 2.2f),
                                 powf(view->fog_colour.z, 1 / 2.2f), 1.0f },
            },
        },
        .swapchain = swapchain,
        .label = "camera",
    });
    terrain_draw(view, gpu.terrain_pipeline, false);
    sg_end_pass();
    glEndQuery(GL_TIME_ELAPSED);
    gpu.frame++;
}

static void read_attachment(GLenum attachment, float *out)
{
    glReadBuffer(attachment);
    glPixelStorei(GL_PACK_ALIGNMENT, 4);
    glReadPixels(0, 0, gpu.config.check_width, gpu.config.check_height, GL_RGBA, GL_FLOAT, out);
}

void gpu_render_check(const GpuView *view, float *levels, float *points)
{
    if (view->flashlight) {
        shadow_pass(view);
    }
    sg_begin_pass(&(sg_pass){
        .action = {
            .colors[0] = { .load_action = SG_LOADACTION_CLEAR, .clear_value = { 0 } },
            .colors[1] = { .load_action = SG_LOADACTION_CLEAR, .clear_value = { 0 } },
            .depth = { .load_action = SG_LOADACTION_CLEAR, .clear_value = 1.0f },
        },
        .attachments = {
            .colors[0] = gpu.check_colour_attachment,
            .colors[1] = gpu.check_point_attachment,
            .depth_stencil = gpu.check_depth_attachment,
        },
        .label = "light check",
    });
    terrain_draw(view, gpu.check_pipeline, true);
    /* sokol_gfx has no readback; its framebuffer is still bound, so read it here. */
    read_attachment(GL_COLOR_ATTACHMENT0, levels);
    read_attachment(GL_COLOR_ATTACHMENT1, points);
    sg_reset_state_cache();
    sg_end_pass();
}

GpuStats gpu_stats(void)
{
    return (GpuStats){
        .pages_used = gpu.config.pages - gpu.free_count,
        .page_high_water = gpu.high_water,
        .quads = gpu.quads,
        .visible_pages = gpu.visible_count,
        .shadow_pages = gpu.shadow_count,
        .chunks_drawn = gpu.chunks_drawn,
    };
}

bool gpu_times(GpuTimes *out)
{
    *out = gpu.times;
    return gpu.times_valid;
}
