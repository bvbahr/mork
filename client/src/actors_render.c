#include "actors_render.h"

#include <math.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>

/* The actor shader reads a bone as three texels, a row-major 3x4 transform, one row per texel. */
static_assert(MORK_FLOATS_PER_BONE == 3 * 4, "the actor shader's texels per bone");

constexpr float NEAR_PLANE = 0.1f;
constexpr float FAR_PLANE = 600.0f;
/* Half the ground square's side, in metres; it moves with the camera. */
constexpr float GROUND_REACH = 300.0f;

const sg_color ACTORS_SKY = { 0.55f, 0.62f, 0.70f, 1.0f };

/* Shared by both fragment shaders: a sun, a sky and a fog toward the horizon. Vertex colours are
   linear; the swapchain is not. */
#define LIGHTING                                                                                                       \
    "const vec3 sun = normalize(vec3(0.45, 0.8, 0.35));\n"                                                             \
    "uniform vec4 sky;\n"                                                                                              \
    "vec3 lit(vec3 albedo, vec3 n, float distance) {\n"                                                                \
    "  float direct = max(dot(n, sun), 0.0);\n"                                                                        \
    "  float hemi = 0.5 + 0.5 * n.y;\n"                                                                                \
    "  vec3 c = albedo * (0.9 * direct + mix(0.18, 0.38, hemi));\n"                                                    \
    "  float fog = 1.0 - exp(-distance * 0.004);\n"                                                                    \
    "  return mix(pow(c, vec3(1.0 / 2.2)), sky.rgb, fog);\n"                                                           \
    "}\n"

/* The fragment stage's uniform block, LIGHTING's, the same in both shaders. */
constexpr int LIGHTING_BLOCK = 1;
static const sg_shader_uniform_block LIGHTING_UNIFORMS = {
    .stage = SG_SHADERSTAGE_FRAGMENT,
    .size = sizeof(sg_color),
    .glsl_uniforms[0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "sky" },
};

static const char *const ACTOR_VS = "#version 410\n"
                                    "uniform mat4 view_proj;\n"
                                    "uniform int first_row;\n"
                                    "uniform sampler2D palette;\n"
                                    "layout(location = 0) in vec3 position;\n"
                                    "layout(location = 1) in vec3 normal;\n"
                                    "layout(location = 2) in vec4 color;\n"
                                    "layout(location = 3) in uint bone;\n"
                                    /* The actor's feet relative to the camera, and its yaw. */
                                    "layout(location = 4) in vec4 placement;\n"
                                    "out vec3 v_normal;\n"
                                    "out vec3 v_color;\n"
                                    "out float v_distance;\n"
                                    "void main() {\n"
                                    "  ivec2 at = ivec2(int(bone) * 3, first_row + gl_InstanceID);\n"
                                    "  vec4 r0 = texelFetch(palette, at, 0);\n"
                                    "  vec4 r1 = texelFetch(palette, at + ivec2(1, 0), 0);\n"
                                    "  vec4 r2 = texelFetch(palette, at + ivec2(2, 0), 0);\n"
                                    "  vec4 p = vec4(position, 1.0);\n"
                                    "  vec3 body = vec3(dot(r0, p), dot(r1, p), dot(r2, p));\n"
                                    "  vec3 n = vec3(dot(r0.xyz, normal), dot(r1.xyz, normal), dot(r2.xyz, normal));\n"
                                    "  float c = cos(placement.w), s = sin(placement.w);\n"
                                    "  mat3 yaw = mat3(c, 0.0, -s, 0.0, 1.0, 0.0, s, 0.0, c);\n"
                                    "  vec3 seen = yaw * body + placement.xyz;\n"
                                    "  v_normal = yaw * n;\n"
                                    "  v_color = color.rgb;\n"
                                    "  v_distance = length(seen);\n"
                                    "  gl_Position = view_proj * vec4(seen, 1.0);\n"
                                    "}\n";

static const char *const ACTOR_FS = "#version 410\n" LIGHTING "in vec3 v_normal;\n"
                                    "in vec3 v_color;\n"
                                    "in float v_distance;\n"
                                    "out vec4 frag;\n"
                                    "void main() {\n"
                                    "  frag = vec4(lit(v_color, normalize(v_normal), v_distance), 1.0);\n"
                                    "}\n";

static const char *const GROUND_VS = "#version 410\n"
                                     "uniform mat4 view_proj;\n"
                                     /* The height below the camera; the camera's offset in its chunk, x and z. */
                                     "uniform vec4 ground;\n"
                                     "layout(location = 0) in vec2 xz;\n"
                                     "out vec3 v_seen;\n"
                                     "out vec2 v_chunk_xz;\n"
                                     "void main() {\n"
                                     "  v_seen = vec3(xz.x, ground.x, xz.y);\n"
                                     "  v_chunk_xz = xz + ground.yz;\n"
                                     "  gl_Position = view_proj * vec4(v_seen, 1.0);\n"
                                     "}\n";

/* Checkers a metre across, so a chunk's edge, a whole number of them, never breaks the pattern. */
static const char *const GROUND_FS = "#version 410\n" LIGHTING "in vec3 v_seen;\n"
                                     "in vec2 v_chunk_xz;\n"
                                     "out vec4 frag;\n"
                                     "void main() {\n"
                                     "  vec2 cell = floor(v_chunk_xz);\n"
                                     "  float checker = mod(cell.x + cell.y, 2.0);\n"
                                     "  vec3 albedo = mix(vec3(0.20, 0.24, 0.16), vec3(0.24, 0.28, 0.19), checker);\n"
                                     "  frag = vec4(lit(albedo, vec3(0.0, 1.0, 0.0), length(v_seen)), 1.0);\n"
                                     "}\n";

typedef struct ActorUniforms {
    float view_proj[16];
    int32_t first_row;
    int32_t pad[3];
} ActorUniforms;

typedef struct GroundUniforms {
    float view_proj[16];
    float ground[4];
} GroundUniforms;

static sg_pipeline make_actor_pipeline(void)
{
    sg_shader shader = sg_make_shader(&(sg_shader_desc){
        .vertex_func.source = ACTOR_VS,
        .fragment_func.source = ACTOR_FS,
        .attrs = {
            [0] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "position" },
            [1] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "normal" },
            [2] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "color" },
            [3] = { .base_type = SG_SHADERATTRBASETYPE_UINT, .glsl_name = "bone" },
            [4] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "placement" },
        },
        .uniform_blocks[0] = {
            .stage = SG_SHADERSTAGE_VERTEX,
            .size = sizeof(ActorUniforms),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_MAT4, .glsl_name = "view_proj" },
                [1] = { .type = SG_UNIFORMTYPE_INT, .glsl_name = "first_row" },
            },
        },
        .uniform_blocks[LIGHTING_BLOCK] = LIGHTING_UNIFORMS,
        .views[0].texture = {
            .stage = SG_SHADERSTAGE_VERTEX,
            .image_type = SG_IMAGETYPE_2D,
            .sample_type = SG_IMAGESAMPLETYPE_UNFILTERABLE_FLOAT,
        },
        .samplers[0] = { .stage = SG_SHADERSTAGE_VERTEX, .sampler_type = SG_SAMPLERTYPE_NONFILTERING },
        .texture_sampler_pairs[0] = {
            .stage = SG_SHADERSTAGE_VERTEX, .view_slot = 0, .sampler_slot = 0, .glsl_name = "palette",
        },
        .label = "actor shader",
    });
    return sg_make_pipeline(&(sg_pipeline_desc){
        .shader = shader,
        .layout = {
            .buffers = {
                [0] = { .stride = sizeof(MorkActorVertex) },
                [1] = { .stride = sizeof(MorkPlacement), .step_func = SG_VERTEXSTEP_PER_INSTANCE },
            },
            .attrs = {
                [0] = { .buffer_index = 0, .offset = offsetof(MorkActorVertex, position), .format = SG_VERTEXFORMAT_FLOAT3 },
                [1] = { .buffer_index = 0, .offset = offsetof(MorkActorVertex, normal), .format = SG_VERTEXFORMAT_FLOAT3 },
                [2] = { .buffer_index = 0, .offset = offsetof(MorkActorVertex, color), .format = SG_VERTEXFORMAT_FLOAT4 },
                [3] = { .buffer_index = 0, .offset = offsetof(MorkActorVertex, bone), .format = SG_VERTEXFORMAT_UINT },
                [4] = { .buffer_index = 1, .offset = 0, .format = SG_VERTEXFORMAT_FLOAT4 },
            },
        },
        .index_type = SG_INDEXTYPE_UINT32,
        .depth = { .compare = SG_COMPAREFUNC_LESS_EQUAL, .write_enabled = true },
        .cull_mode = SG_CULLMODE_BACK,
        .face_winding = SG_FACEWINDING_CCW,
        .label = "actor pipeline",
    });
}

static sg_pipeline make_ground_pipeline(void)
{
    sg_shader shader = sg_make_shader(&(sg_shader_desc){
        .vertex_func.source = GROUND_VS,
        .fragment_func.source = GROUND_FS,
        .attrs[0] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "xz" },
        .uniform_blocks[0] = {
            .stage = SG_SHADERSTAGE_VERTEX,
            .size = sizeof(GroundUniforms),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_MAT4, .glsl_name = "view_proj" },
                [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "ground" },
            },
        },
        .uniform_blocks[LIGHTING_BLOCK] = LIGHTING_UNIFORMS,
        .label = "ground shader",
    });
    return sg_make_pipeline(&(sg_pipeline_desc){
        .shader = shader,
        .layout.attrs[0].format = SG_VERTEXFORMAT_FLOAT2,
        .depth = { .compare = SG_COMPAREFUNC_LESS_EQUAL, .write_enabled = true },
        .label = "ground pipeline",
    });
}

bool actors_render_supported(void)
{
    return sg_query_backend() == SG_BACKEND_GLCORE;
}

bool actors_render_init(ActorsRenderer *renderer, MorkCore *core, uint32_t capacity, uint32_t row_floats)
{
    memset(renderer, 0, sizeof *renderer);
    uint32_t kinds = 0;
    if (mork_core_actor_kinds(core, &kinds) != MorkResult_Ok || kinds > MORK_MAX_ACTOR_KINDS) {
        fprintf(stderr, "actors: the core holds no actor kinds the renderer can draw\n");
        return false;
    }
    renderer->kind_count = kinds;
    for (uint32_t kind = 0; kind < kinds; kind++) {
        MorkActorMesh mesh = {};
        if (mork_core_actor_mesh(core, kind, &mesh) != MorkResult_Ok) {
            fprintf(stderr, "actors: the core refused kind %u's mesh\n", (unsigned)kind);
            return false;
        }
        renderer->vertices[kind] = sg_make_buffer(&(sg_buffer_desc){
            .data = { mesh.vertices, mesh.vertex_count * sizeof *mesh.vertices },
            .label = "actor mesh vertices",
        });
        renderer->indices[kind] = sg_make_buffer(&(sg_buffer_desc){
            .usage.index_buffer = true,
            .data = { mesh.indices, mesh.index_count * sizeof *mesh.indices },
            .label = "actor mesh indices",
        });
        renderer->index_counts[kind] = mesh.index_count;
    }
    renderer->palette = sg_make_image(&(sg_image_desc){
        .usage.write_transient = true,
        .width = (int)(row_floats / 4),
        .height = (int)capacity,
        .pixel_format = SG_PIXELFORMAT_RGBA32F,
        .label = "actor palette",
    });
    renderer->palette_view = sg_make_view(&(sg_view_desc){ .texture.image = renderer->palette });
    renderer->nearest = sg_make_sampler(&(sg_sampler_desc){
        .min_filter = SG_FILTER_NEAREST,
        .mag_filter = SG_FILTER_NEAREST,
        .wrap_u = SG_WRAP_CLAMP_TO_EDGE,
        .wrap_v = SG_WRAP_CLAMP_TO_EDGE,
    });
    renderer->placements = sg_make_buffer(&(sg_buffer_desc){
        .usage.write_transient = true,
        .size = (size_t)capacity * sizeof(MorkPlacement),
        .label = "actor placements",
    });
    const float r = GROUND_REACH;
    const float quad[] = { -r, -r, r, -r, r, r, -r, -r, r, r, -r, r };
    renderer->ground = sg_make_buffer(&(sg_buffer_desc){ .data = SG_RANGE(quad), .label = "ground" });
    renderer->actor_pipeline = make_actor_pipeline();
    renderer->ground_pipeline = make_ground_pipeline();
    if (sg_query_pipeline_state(renderer->actor_pipeline) != SG_RESOURCESTATE_VALID
        || sg_query_pipeline_state(renderer->ground_pipeline) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "actors: the GPU refused a pipeline\n");
        return false;
    }
    return true;
}

void actors_render_shutdown(ActorsRenderer *renderer)
{
    /* sg_shutdown releases every resource; nothing outlives it. */
    memset(renderer, 0, sizeof *renderer);
}

void actors_render_upload(ActorsRenderer *renderer, const MorkActorsView *view)
{
    for (uint32_t kind = 0; kind < renderer->kind_count; kind++) {
        renderer->drawn[kind] = kind < view->kind_count ? view->kinds[kind] : (MorkKindRange){};
    }
    if (view->rows == 0) {
        return;
    }
    sg_write_image_transient(&(sg_write_image_desc){
        .src.data = { view->palette, (size_t)view->rows * view->row_floats * sizeof(float) },
        .dst.image = renderer->palette,
        .size = { .width = (int)(view->row_floats / 4), .height = (int)view->rows, .num_slices = 1 },
    });
    sg_write_buffer_transient(&(sg_write_buffer_desc){
        .src.data = { view->placements, (size_t)view->rows * sizeof(MorkPlacement) },
        .dst.buffer = renderer->placements,
    });
}

/* Column-major, as GL takes them. */
static void multiply(const float a[16], const float b[16], float out[16])
{
    for (int column = 0; column < 4; column++) {
        for (int row = 0; row < 4; row++) {
            float sum = 0;
            for (int k = 0; k < 4; k++) {
                sum += a[k * 4 + row] * b[column * 4 + k];
            }
            out[column * 4 + row] = sum;
        }
    }
}

static void view_projection(const Camera *camera, float aspect, float out[16])
{
    const float *f = camera->forward;
    float right[3] = { -f[2], 0, f[0] };
    float length = sqrtf(right[0] * right[0] + right[2] * right[2]);
    right[0] /= length;
    right[2] /= length;
    const float up[3] = {
        right[1] * f[2] - right[2] * f[1],
        right[2] * f[0] - right[0] * f[2],
        right[0] * f[1] - right[1] * f[0],
    };
    const float view[16] = {
        right[0], up[0], -f[0], 0, right[1], up[1], -f[1], 0, right[2], up[2], -f[2], 0, 0, 0, 0, 1,
    };
    float focal = 1.0f / tanf(camera->fov_y * 0.5f);
    const float projection[16] = {
        focal / aspect, 0, 0, 0, 0, focal, 0, 0, 0, 0, (FAR_PLANE + NEAR_PLANE) / (NEAR_PLANE - FAR_PLANE), -1,
        0, 0, 2 * FAR_PLANE * NEAR_PLANE / (NEAR_PLANE - FAR_PLANE), 0,
    };
    multiply(projection, view, out);
}

void actors_render_ground(const ActorsRenderer *renderer, const Camera *camera, MorkPosition ground, float aspect)
{
    float below[3] = {};
    if (mork_position_to(&camera->eye, &ground, below) != MorkResult_Ok) {
        return;
    }
    GroundUniforms uniforms = { .ground = { below[1], camera->eye.offset[0], camera->eye.offset[2], 0 } };
    view_projection(camera, aspect, uniforms.view_proj);
    sg_apply_pipeline(renderer->ground_pipeline);
    sg_apply_bindings(&(sg_bindings){ .vertex_buffers[0] = renderer->ground });
    sg_apply_uniforms(0, &SG_RANGE(uniforms));
    sg_apply_uniforms(LIGHTING_BLOCK, &SG_RANGE(ACTORS_SKY));
    sg_draw(0, 6, 1);
}

void actors_render_draw(const ActorsRenderer *renderer, const Camera *camera, float aspect)
{
    ActorUniforms uniforms = {};
    view_projection(camera, aspect, uniforms.view_proj);
    sg_apply_pipeline(renderer->actor_pipeline);
    sg_apply_uniforms(LIGHTING_BLOCK, &SG_RANGE(ACTORS_SKY));
    for (uint32_t kind = 0; kind < renderer->kind_count; kind++) {
        const MorkKindRange *range = &renderer->drawn[kind];
        if (range->rows == 0) {
            continue;
        }
        /* No base instance below GL 4.2: the placements start at the kind's first row by offset, and
           the palette's by uniform. */
        sg_apply_bindings(&(sg_bindings){
            .vertex_buffers = { renderer->vertices[kind], renderer->placements },
            .vertex_buffer_offsets[1] = (int)(range->first_row * sizeof(MorkPlacement)),
            .index_buffer = renderer->indices[kind],
            .views[0] = renderer->palette_view,
            .samplers[0] = renderer->nearest,
        });
        uniforms.first_row = (int32_t)range->first_row;
        sg_apply_uniforms(0, &SG_RANGE(uniforms));
        sg_draw(0, (int)renderer->index_counts[kind], (int)range->rows);
    }
}
