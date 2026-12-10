#include "actors_render.h"

#include <stddef.h>
#include <stdio.h>
#include <string.h>

#include "world_target.h"

/* The actor shader reads a bone as three texels, a row-major 3x4 transform, one row per texel. */
static_assert(MORK_FLOATS_PER_BONE == 3 * 4, "the actor shader's texels per bone");

/* Content's sun, the frame's sky and its fog, which fades to the sky as the terrain's does. An actor
   is drawn at the sky's level through the terrain's light curve, in the sky light's hue, as under
   open sky, the sun's and the sky's shares shading it: outdoors the sim's light, and in a cave
   brighter than the sim, never darker, until actors are lit where they stand; under a sky of no
   light, black, fogged or not, as unlit terrain is. Vertex colours and the sky light are linear; the
   target is not. */
#define LIGHTING                                                                                                       \
    SKY_GLSL "uniform vec4 sun;\n"                                                                                     \
    "uniform vec4 fog;\n"                                                                                              \
    /* The sun's share of a face square to it, and the sky's of a face looking down and up. */                        \
    "uniform vec4 shares;\n"                                                                                           \
    /* The terrain's light curve (LightCurve), its own slot unused. */                                                \
    "uniform vec4 curve;\n"                                                                                            \
    "vec3 lit(vec3 albedo, vec3 n, float distance) {\n"                                                                \
    "  float direct = max(dot(n, sun.xyz), 0.0);\n"                                                                    \
    "  float hemi = 0.5 + 0.5 * n.y;\n"                                                                                \
    "  float level = sky.w * curve.w;\n"                                                                               \
    "  vec3 light = brightness(curve, level) * sky_light.rgb;\n"                                                       \
    "  vec3 c = albedo * light * (shares.x * direct + mix(shares.y, shares.z, hemi));\n"                               \
    "  float fogged = clamp((distance - fog.x) / (fog.y - fog.x), 0.0, 1.0);\n"                                        \
    "  return fade(pow(c, vec3(1.0 / GAMMA)), level, fogged);\n"                                                       \
    "}\n"

/* The fragment stage's uniform blocks: LIGHTING's from content, and the frame's sky. */
constexpr int LIGHTING_BLOCK = 1;
constexpr int SKY_BLOCK = 2;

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

typedef struct ActorUniforms {
    float view_proj[16];
    int32_t first_row;
    int32_t pad[3];
} ActorUniforms;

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
        .uniform_blocks[LIGHTING_BLOCK] = {
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .size = sizeof(ActorLighting),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "sun" },
                [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "fog" },
                [2] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "shares" },
                [3] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "curve" },
            },
        },
        .uniform_blocks[SKY_BLOCK] = {
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .size = sizeof(SkyUniforms),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "sky" },
                [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "sky_light" },
            },
        },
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
        .colors[0].pixel_format = WORLD_COLOUR_FORMAT,
        .depth = { .pixel_format = WORLD_DEPTH_FORMAT, .compare = SG_COMPAREFUNC_LESS_EQUAL, .write_enabled = true },
        .sample_count = 1,
        .cull_mode = SG_CULLMODE_BACK,
        .face_winding = SG_FACEWINDING_CCW,
        .label = "actor pipeline",
    });
}

bool actors_render_supported(void)
{
    return sg_query_backend() == SG_BACKEND_GLCORE;
}

bool actors_render_init(ActorsRenderer *renderer, MorkCore *core, uint32_t capacity, uint32_t row_floats,
                        const MorkViewSettings *view)
{
    memset(renderer, 0, sizeof *renderer);
    const float *sun = view->sun_direction;
    renderer->lighting = (ActorLighting){
        .sun = { sun[0], sun[1], sun[2], 0.0f },
        .fog = { view->fog_start_m, view->fog_end_m },
        .shares = { view->actor_sun_share, view->actor_sky_below_share, view->actor_sky_above_share },
        .curve = light_curve(view, 0.0f),
    };
    uint32_t kinds = 0;
    if (mork_core_actor_kinds(core, &kinds) != MorkResult_Ok || kinds > MORK_MAX_ACTOR_KINDS) {
        fprintf(stderr, "actors: the core holds no actor kinds the renderer can draw\n");
        return false;
    }
    renderer->kind_count = kinds;
    for (uint32_t kind = 0; kind < kinds; kind++) {
        MorkActorMesh mesh = {};
        if (mork_core_actor_mesh(core, kind, &mesh) != MorkResult_Ok) {
            fprintf(stderr, "actors: the core gave an error for kind %u's mesh\n", (unsigned)kind);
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
        renderer->bones[kind] = mesh.bones;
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
    renderer->actor_pipeline = make_actor_pipeline();
    if (sg_query_pipeline_state(renderer->actor_pipeline) != SG_RESOURCESTATE_VALID) {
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

void actors_render_draw(const ActorsRenderer *renderer, const Camera *camera, float aspect, const SkyUniforms *sky)
{
    ActorUniforms uniforms = {};
    camera_view_projection(camera, aspect, uniforms.view_proj);
    sg_apply_pipeline(renderer->actor_pipeline);
    sg_apply_uniforms(LIGHTING_BLOCK, &SG_RANGE(renderer->lighting));
    sg_apply_uniforms(SKY_BLOCK, &(sg_range){ sky, sizeof *sky });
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

ActorsLoad actors_render_load(const ActorsRenderer *renderer)
{
    ActorsLoad load = {};
    for (uint32_t kind = 0; kind < renderer->kind_count; kind++) {
        uint64_t rows = renderer->drawn[kind].rows;
        load.actors += rows;
        /* Three indices a triangle. */
        load.triangles += rows * (renderer->index_counts[kind] / 3);
        load.bones += rows * renderer->bones[kind];
    }
    return load;
}
