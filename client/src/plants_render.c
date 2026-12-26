#include "plants_render.h"

#include <stddef.h>
#include <stdio.h>

#include "gpu.h"
#include "gpu_errors.h"
#include "world_target.h"

#define PLANT_GLSL_TEXT(x) #x
#define PLANT_GLSL_VALUE(x) PLANT_GLSL_TEXT(x)

/* Open-ground lighting for trees and rocks: full sky light modulated by the frame's sky uniforms,
   plus every carried light and beam reaching the fragment, shaded by content's sun and hemisphere
   shares and faded into the world's fog. A struck plant replaces a growing facet-stepped band with
   a constant raw-material colour (split wood on trunks, never needles; pale broken stone on rocks),
   leaving the patch untouched by aim highlight while the surrounding plant glows when aimed at;
   undamaged unhighlighted plants draw with their exact vertex albedo. */
#define PLANT_LIGHTING                                                                                                 \
    "uniform vec4 sun;\n"                                                                                              \
    "uniform vec4 fog;\n"                                                                                              \
    "uniform vec4 shares;\n"                                                                                           \
    "uniform vec4 curve;\n"                                                                                            \
    "const float VOXEL_METRES = float(" PLANT_GLSL_VALUE(MORK_CHUNK_EDGE_METRES) ") / float(" PLANT_GLSL_VALUE(        \
        MORK_CHUNK_EDGE_VOXELS) ");\n"                                                                                 \
    "float carried_at_point(int i, vec3 p) {\n"                                                                        \
    "  vec3 q = p - 0.5;\n"                                                                                            \
    "  ivec3 b = ivec3(floor(q));\n"                                                                                   \
    "  vec3 f = q - vec3(b);\n"                                                                                        \
    "  ivec3 first = b + carried_at[i].xyz;\n"                                                                         \
    "  float c[8];\n"                                                                                                  \
    "  for (int k = 0; k < 8; k++) {\n"                                                                                \
    "    ivec3 v = first + ivec3(k & 1, k >> 2, (k >> 1) & 1);\n"                                                      \
    "    c[k] = carried_level(carried_block(i, (v >> 1) - (carried_at[i].xyz >> 1)), carried_shift(v));\n"             \
    "  }\n"                                                                                                            \
    "  float low = mix(mix(c[0], c[1], f.x), mix(c[2], c[3], f.x), f.z);\n"                                            \
    "  float high = mix(mix(c[4], c[5], f.x), mix(c[6], c[7], f.x), f.z);\n"                                           \
    "  ivec3 in_it = ivec3(floor(p)) - b;\n"                                                                           \
    "  return max(c[in_it.x + 4 * in_it.y + 2 * in_it.z], mix(low, high, f.y));\n"                                     \
    "}\n"                                                                                                              \
    "const vec3 WOUND_COLOURS[2] = vec3[2](\n"                                                                         \
    "  vec3(" PLANT_GLSL_VALUE(PLANTS_WOUND_WOOD_R) ", " PLANT_GLSL_VALUE(PLANTS_WOUND_WOOD_G) ", " PLANT_GLSL_VALUE(  \
        PLANTS_WOUND_WOOD_B) "),\n"                                                                                    \
    "  vec3(" PLANT_GLSL_VALUE(PLANTS_WOUND_ROCK_R) ", " PLANT_GLSL_VALUE(PLANTS_WOUND_ROCK_G) ", " PLANT_GLSL_VALUE(  \
        PLANTS_WOUND_ROCK_B) ")\n"                                                                                     \
    ");\n"                                                                                                             \
    "vec3 plant_albedo(vec3 albedo, float wound_rel, float wound_signed_half, float highlight) {\n"                    \
    "  float half_h = abs(wound_signed_half);\n"                                                                       \
    "  if (half_h > 0.0 && (wound_signed_half < 0.0 || albedo.r >= albedo.g) && abs(wound_rel) <= half_h) {\n"         \
    "    return WOUND_COLOURS[wound_signed_half > 0.0 ? 0 : 1];\n"                                                     \
    "  }\n"                                                                                                            \
    "  return mix(albedo, vec3(" PLANT_GLSL_VALUE(PLANTS_HIGHLIGHT_R) ", " PLANT_GLSL_VALUE(PLANTS_HIGHLIGHT_G) ", "   \
    PLANT_GLSL_VALUE(PLANTS_HIGHLIGHT_B) "), clamp(highlight, 0.0, 1.0) * " PLANT_GLSL_VALUE(PLANTS_HIGHLIGHT_BLEND)   \
    ");\n"                                                                                                             \
    "}\n"                                                                                                              \
    "vec3 plant_lit(vec3 albedo, vec3 n, vec3 seen) {\n"                                                               \
    "  float sky_light_level = curve.z;\n"                                                                             \
    "  float direct = max(dot(n, sun.xyz), 0.0);\n"                                                                    \
    "  float hemi = 0.5 + 0.5 * n.y;\n"                                                                                \
    "  float sky_level = sky_lit(sky_light_level);\n"                                                                  \
    "  vec3 tint = vec3(0.0);\n"                                                                                       \
    "  float most = 0.0;\n"                                                                                            \
    "  float level = sky_level;\n"                                                                                     \
    "  vec3 p = seen / VOXEL_METRES + carried_eye.xyz;\n"                                                              \
    "  float run = 0.0;\n"                                                                                             \
    "  for (int i = 0; i < carried_count.x; i++) {\n"                                                                  \
    "    if (i > 0 && carried_colour[i] != carried_colour[i - 1]) {\n"                                                 \
    "      carried_tint(tint, most, curve, run, carried_colour[i - 1].rgb);\n"                                         \
    "      run = 0.0;\n"                                                                                               \
    "    }\n"                                                                                                          \
    "    vec3 off = abs(p - carried_reach[i].xyz);\n"                                                                  \
    "    if (off.x + off.y + off.z > carried_reach[i].w + 4.5) {\n"                                                    \
    "      continue;\n"                                                                                                \
    "    }\n"                                                                                                          \
    "    vec3 from = p - vec3(carried_at[i].xyz);\n"                                                                   \
    "    float carried = carried_at_point(i, from);\n"                                                                 \
    "    run = max(run, carried);\n"                                                                                   \
    "    level = max(level, carried);\n"                                                                               \
    "  }\n"                                                                                                            \
    "  carried_tint(tint, most, curve, run, carried_colour[max(carried_count.x - 1, 0)].rgb);\n"                       \
    "  if (beam_count.x > 0) {\n"                                                                                      \
    "    level = max(level, beam_light(p, vec3(0.0), false, curve, tint, most));\n"                                    \
    "  }\n"                                                                                                            \
    "  carried_tint(tint, most, curve, sky_level, sky_light.rgb);\n"                                                   \
    "  float shade = shares.x * direct + mix(shares.y, shares.z, hemi);\n"                                             \
    "  vec3 hue = most > 0.0 ? tint / most : vec3(0.0);\n"                                                             \
    "  vec3 lit = lit_hue(lit_surface(albedo, brightness(curve, level), 1.0, shade), hue);\n"                          \
    "  return fade(curve, fog, lit_checked(lit, seen, CHECK_ACTOR), level, sky_light_level, length(seen));\n"          \
    "}\n"

constexpr int PLANT_LIGHTING_BLOCK = 1;
constexpr int PLANT_SKY_BLOCK = 2;
constexpr int PLANT_CARRIED_BLOCK = 3;
constexpr int PLANT_BEAM_BLOCK = 4;

static const char *const PLANT_VS = "#version 430\n"
                                    "uniform mat4 view_proj;\n"
                                    "layout(location = 0) in vec3 position;\n"
                                    "layout(location = 1) in vec3 normal;\n"
                                    "layout(location = 2) in vec4 color;\n"
                                    "layout(location = 3) in vec4 place;\n"
                                    "layout(location = 4) in vec4 style;\n"
                                    "out vec3 v_normal;\n"
                                    "out vec3 v_color;\n"
                                    "out vec3 v_seen;\n"
                                    "out float v_wound_rel;\n"
                                    "flat out vec2 v_wound;\n"
                                    "void main() {\n"
                                    "  float c = cos(place.w), s = sin(place.w);\n"
                                    "  mat3 yaw = mat3(c, 0.0, -s, 0.0, 1.0, 0.0, s, 0.0, c);\n"
                                    "  vec3 seen = yaw * (position * style.x) + place.xyz;\n"
                                    "  float edge_step = style.w > 0.0\n"
                                    "    ? (normal.x * " PLANT_GLSL_VALUE(PLANTS_TRUNK_EDGE_X)
                                    " - normal.z * " PLANT_GLSL_VALUE(PLANTS_TRUNK_EDGE_Z) ")\n"
                                    "    : (normal.x * " PLANT_GLSL_VALUE(PLANTS_ROCK_EDGE_X)
                                    " - normal.z * " PLANT_GLSL_VALUE(PLANTS_ROCK_EDGE_Z) ") * style.y;\n"
                                    "  v_normal = yaw * normal;\n"
                                    "  v_color = color.rgb;\n"
                                    "  v_seen = seen;\n"
                                    "  v_wound_rel = position.y * style.x + edge_step - style.y;\n"
                                    "  v_wound = vec2(style.w, style.z);\n"
                                    "  gl_Position = view_proj * vec4(seen, 1.0);\n"
                                    "}\n";

static const char *const PLANT_FS_HEAD = "#version 430\n" SKY_GLSL;
static const char *const PLANT_FS = PLANT_LIGHTING "in vec3 v_normal;\n"
                                    "in vec3 v_color;\n"
                                    "in vec3 v_seen;\n"
                                    "in float v_wound_rel;\n"
                                    "flat in vec2 v_wound;\n"
                                    "layout(location = 0) out vec4 frag;\n"
                                    "void main() {\n"
                                    "  vec3 albedo = plant_albedo(v_color, v_wound_rel, v_wound.x, v_wound.y);\n"
                                    "  frag = vec4(plant_lit(albedo, normalize(v_normal), v_seen), 1.0);\n"
                                    "}\n";

typedef struct PlantUniforms {
    float view_proj[16];
} PlantUniforms;

constexpr size_t PLANT_FS_CAPACITY = 16384;

static sg_pipeline make_plant_pipeline(LightCheckShading check, sg_shader *shader)
{
    static char head[PLANT_FS_CAPACITY];
    static char fragment[PLANT_FS_CAPACITY];
    static char after[PLANT_FS_CAPACITY];
    const char *checked = light_check_head(head, sizeof head, PLANT_FS_HEAD, check);
    const char *beamed = beams_shader(after, sizeof after, false, PLANT_FS);
    const char *source =
        checked == nullptr || beamed == nullptr ? nullptr : carried_shader(fragment, sizeof fragment, checked, beamed);
    if (source == nullptr) {
        *shader = (sg_shader){};
        return (sg_pipeline){};
    }
    sg_shader_desc description = {
        .vertex_func.source = PLANT_VS,
        .fragment_func.source = source,
        .attrs = {
            [0] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "position" },
            [1] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "normal" },
            [2] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "color" },
            [3] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "place" },
            [4] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "style" },
        },
        .uniform_blocks[0] = {
            .stage = SG_SHADERSTAGE_VERTEX,
            .size = sizeof(PlantUniforms),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_MAT4, .glsl_name = "view_proj" },
            },
        },
        .uniform_blocks[PLANT_LIGHTING_BLOCK] = {
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .size = sizeof(PlantLighting),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "sun" },
                [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "fog" },
                [2] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "shares" },
                [3] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "curve" },
            },
        },
        .uniform_blocks[PLANT_SKY_BLOCK] = {
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .size = sizeof(SkyUniforms),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "sky" },
                [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "sky_light" },
            },
        },
        .uniform_blocks[PLANT_CARRIED_BLOCK] = {
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .size = sizeof(CarriedUniforms),
            .glsl_uniforms = { CARRIED_UNIFORMS(0) },
        },
        .uniform_blocks[PLANT_BEAM_BLOCK] = {
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .size = sizeof(BeamUniforms),
            .glsl_uniforms = { BEAM_UNIFORMS },
        },
        .views[0].storage_buffer = {
            .stage = SG_SHADERSTAGE_FRAGMENT, .readonly = true, .glsl_binding_n = CARRIED_BINDING,
        },
        .views[1].storage_buffer = {
            .stage = SG_SHADERSTAGE_FRAGMENT, .readonly = true, .glsl_binding_n = BEAMS_BINDING,
        },
        .label = "plant shader",
    };
    *shader = sg_make_shader(&description);
    sg_pipeline_desc pip = {
        .shader = *shader,
        .layout = {
            .buffers = {
                [0] = { .stride = sizeof(PlantVertex) },
                [1] = { .stride = sizeof(PlantInstanceGpu), .step_func = SG_VERTEXSTEP_PER_INSTANCE },
            },
            .attrs = {
                [0] = { .buffer_index = 0, .offset = offsetof(PlantVertex, pos), .format = SG_VERTEXFORMAT_FLOAT3 },
                [1] = { .buffer_index = 0, .offset = offsetof(PlantVertex, normal), .format = SG_VERTEXFORMAT_FLOAT3 },
                [2] = { .buffer_index = 0, .offset = offsetof(PlantVertex, color), .format = SG_VERTEXFORMAT_FLOAT4 },
                [3] = { .buffer_index = 1, .offset = offsetof(PlantInstanceGpu, place), .format = SG_VERTEXFORMAT_FLOAT4 },
                [4] = { .buffer_index = 1, .offset = offsetof(PlantInstanceGpu, style), .format = SG_VERTEXFORMAT_FLOAT4 },
            },
        },
        .color_count = check.on ? 3 : 1,
        .colors[0].pixel_format = WORLD_COLOUR_FORMAT,
        .depth = { .pixel_format = WORLD_DEPTH_FORMAT, .compare = SG_COMPAREFUNC_LESS_EQUAL, .write_enabled = true },
        .sample_count = 1,
        .cull_mode = SG_CULLMODE_BACK,
        .face_winding = SG_FACEWINDING_CCW,
        .label = "plant pipeline",
    };
    if (check.on) {
        pip.colors[1].pixel_format = LIGHT_CHECK_FORMAT;
        pip.colors[2] = (sg_color_target_state){
            .pixel_format = LIGHT_CHECK_PART_FORMAT,
            .write_mask = SG_COLORMASK_NONE,
        };
    }
    return sg_make_pipeline(&pip);
}

static bool ensure_gpu(PlantsRenderer *renderer)
{
    if (renderer->gpu_ready) {
        return true;
    }
    if (!gpu_errors_clear(gpu_next_error)) {
        fprintf(stderr, "plants: the GPU context is lost or stays in error\n");
        return false;
    }
    if (!plants_mesh_table_embedded(&renderer->meshes, &renderer->owned_vertices)) {
        return false;
    }
    renderer->pipeline = make_plant_pipeline(renderer->check, &renderer->shader);
    renderer->vertices = sg_make_buffer(&(sg_buffer_desc){
        .data = { renderer->meshes.vertices, (size_t)renderer->meshes.vertex_count * sizeof(PlantVertex) },
        .label = "plant mesh vertices",
    });
    renderer->instances = sg_make_buffer(&(sg_buffer_desc){
        .size = (size_t)PLANTS_MAX_INSTANCES * sizeof(PlantInstanceGpu),
        .usage.write_transient = true,
        .label = "plant instances",
    });
    bool refused = sg_query_pipeline_state(renderer->pipeline) != SG_RESOURCESTATE_VALID
                || sg_query_buffer_state(renderer->vertices) != SG_RESOURCESTATE_VALID
                || sg_query_buffer_state(renderer->instances) != SG_RESOURCESTATE_VALID;
    if (gpu_errors_failed(gpu_next_error) || refused) {
        fprintf(stderr, "plants: the GPU refused the pipeline or buffers\n");
        plants_render_shutdown(renderer);
        return false;
    }
    renderer->gpu_ready = true;
    return true;
}

bool plants_render_init(PlantsRenderer *renderer, const MorkViewSettings *view, LightCheckShading check, bool faceted)
{
    *renderer = (PlantsRenderer){};
    const float *sun = view->sun_direction;
    renderer->lighting = (PlantLighting){
        .sun = { sun[0], sun[1], sun[2], 0.0f },
        .shares = { view->actor_sun_share, view->actor_sky_below_share, view->actor_sky_above_share },
        .curve = light_curve(view, 0.0f),
    };
    renderer->check = check;
    return !faceted || ensure_gpu(renderer);
}

void plants_render_reset(PlantsRenderer *renderer)
{
    plants_scene_reset(&renderer->scene);
}

void plants_render_shutdown(PlantsRenderer *renderer)
{
    sg_destroy_buffer(renderer->instances);
    sg_destroy_buffer(renderer->vertices);
    sg_destroy_pipeline(renderer->pipeline);
    sg_destroy_shader(renderer->shader);
    plants_mesh_table_free(&renderer->meshes, &renderer->owned_vertices);
    plants_scene_shutdown(&renderer->scene);
    *renderer = (PlantsRenderer){};
}

bool plants_render_upload(PlantsRenderer *renderer, MorkCore *core, const Camera *camera, float aspect, bool faceted,
                          bool fetch_from_core)
{
    if (!faceted) {
        return plants_scene_prepare(&renderer->scene, nullptr, nullptr, camera, aspect, false, false);
    }
    if (!ensure_gpu(renderer)) {
        return false;
    }
    if (!plants_scene_prepare(&renderer->scene, core, &renderer->meshes, camera, aspect, true, fetch_from_core)) {
        return false;
    }
    if (renderer->scene.frame_instances > 0u) {
        sg_write_buffer_transient(&(sg_write_buffer_desc){
            .src.data = { renderer->scene.store->sorted,
                          (size_t)renderer->scene.frame_instances * sizeof(PlantInstanceGpu) },
            .dst.buffer = renderer->instances,
        });
    }
    return true;
}

void plants_render_draw(const PlantsRenderer *renderer, const Camera *camera, float aspect, const SkyUniforms *sky,
                        const CarriedLights *carried, const CarriedUniforms *seen, const BeamLights *beams,
                        const BeamUniforms *beamed)
{
    if (!renderer->gpu_ready || renderer->scene.frame_instances == 0u) {
        return;
    }
    gpu_span_begin(GPU_SPAN_PLANTS);
    PlantUniforms uniforms = {};
    camera_view_projection(camera, aspect, uniforms.view_proj);
    sg_apply_pipeline(renderer->pipeline);
    sg_apply_uniforms(0, &SG_RANGE(uniforms));
    sg_apply_uniforms(PLANT_LIGHTING_BLOCK, &SG_RANGE(renderer->lighting));
    sg_apply_uniforms(PLANT_SKY_BLOCK, &(sg_range){ sky, sizeof *sky });
    sg_apply_uniforms(PLANT_CARRIED_BLOCK, &(sg_range){ seen, sizeof *seen });
    sg_apply_uniforms(PLANT_BEAM_BLOCK, &(sg_range){ beamed, sizeof *beamed });
    for (uint32_t b = 0; b < PLANTS_BUCKETS; b++) {
        const PlantBucketRange *range = &renderer->scene.ranges[b];
        if (range->count == 0u) {
            continue;
        }
        const PlantMeshEntry *mesh = &renderer->meshes.entries[b];
        sg_apply_bindings(&(sg_bindings){
            .vertex_buffers = { renderer->vertices, renderer->instances },
            .vertex_buffer_offsets = {
                [1] = (int)((size_t)range->first * sizeof(PlantInstanceGpu)),
            },
            .views = { carried->grids_view, beams->boxes_view },
        });
        sg_draw((int)mesh->first, (int)mesh->count, (int)range->count);
    }
    gpu_span_end(GPU_SPAN_PLANTS);
}
