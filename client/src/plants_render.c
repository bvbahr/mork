#include "plants_render.h"

#include <inttypes.h>
#include <math.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>

#include "gpu.h"
#include "gpu_errors.h"
#include "haze.h"
#include "world_target.h"

#define PLANT_GLSL_TEXT(x) #x
#define PLANT_GLSL_VALUE(x) PLANT_GLSL_TEXT(x)

/* Open-ground lighting for trees and rocks: full sky light modulated by the frame's sky uniforms,
   plus the light of the world's blocks over the plant (`core/src/world/plants/glow.rs`) and every carried light and beam reaching the fragment, shaded by content's sun and hemisphere
   shares and faded into the world's fog. */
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
    "flat in vec3 v_glow_at[2];\n"                                                                                     \
    "flat in vec2 v_glow[2];\n"                                                                                        \
    "float glow_level(vec3 seen) {\n"                                                                                  \
    "  float level = 0.0;\n"                                                                                           \
    "  for (int i = 0; i < 2; i++) {\n"                                                                                \
    "    vec3 off = max(abs(seen - v_glow_at[i]) / VOXEL_METRES - 0.5, 0.0);\n"                                        \
    "    level = max(level, min(v_glow[i].y - off.x - off.y - off.z, v_glow[i].x));\n"                                 \
    "  }\n"                                                                                                            \
    "  return level;\n"                                                                                                \
    "}\n"                                                                                                              \
    /* `n` is the way the surface faces, or, with the trial's shade, the shade the vertex stage worked out of it. */     \
    "vec3 plant_lit(vec3 albedo, vec3 n, vec3 seen) {\n"                                                               \
    "  float sky_light_level = curve.z;\n"                                                                             \
    "#ifndef SHADE\n"                                                                                                  \
    "  float direct = max(dot(n, sun.xyz), 0.0);\n"                                                                    \
    "  float hemi = 0.5 + 0.5 * n.y;\n"                                                                                \
    "#endif\n"                                                                                                         \
    "  float sky_level = sky_lit(sky_light_level);\n"                                                                  \
    "  vec3 tint = vec3(0.0);\n"                                                                                       \
    "  float most = 0.0;\n"                                                                                            \
    "  float block_level = glow_level(seen);\n"                                                                        \
    "  float level = max(sky_level, block_level);\n"                                                                   \
    "  vec3 p = seen / VOXEL_METRES + carried_eye.xyz;\n"                                                              \
    /* The sources a read each first, then the beams, walked only where they add to those. */                          \
    "  carried_tint(tint, most, curve, sky_level, sky_light.rgb);\n"                                                   \
    "  carried_tint(tint, most, curve, block_level, vec3(1.0));\n"                                                     \
    "  if (beam_count.x > 0) {\n"                                                                                      \
    "    level = max(level, beam_light(p, vec3(0.0), false, curve, vec2(sky_level, block_level), sky_light.rgb,\n"     \
    "                                  tint, most));\n"                                                                \
    "  }\n"                                                                                                            \
    "  float run = 0.0;\n"                                                                                             \
    "  for (int i = 0; i < carried_count.x; i++) {\n"                                                                  \
    "    if (i > 0 && carried_colour[i].rgb != carried_colour[i - 1].rgb) {\n"                                         \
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
    "#ifndef SHADE\n"                                                                                                  \
    "  float shade = shares.x * direct + mix(shares.y, shares.z, hemi);\n"                                             \
    "#else\n"                                                                                                          \
    "  vec3 shade = n;\n"                                                                                              \
    "#endif\n"                                                                                                         \
    "  vec3 hue = most > 0.0 ? tint / most : vec3(0.0);\n"                                                             \
    "  vec3 lit = lit_hue(lit_surface(albedo, brightness(curve, level), 1.0, shade), hue);\n"                          \
    "  lit = lit_checked(lit, seen, CHECK_PLANT);\n"                                                                   \
    "#ifdef HAZE\n"                                                                                                   \
    "  return hazed(haze_over(curve, fog, sky_light_level, seen), lit, level);\n"                                     \
    "#else\n"                                                                                                         \
    "  return fade(curve, fog, lit, level, sky_light_level, length(seen));\n"                                         \
    "#endif\n"                                                                                                        \
    "}\n"

constexpr int PLANT_LIGHTING_BLOCK = 1;
constexpr int PLANT_SKY_BLOCK = 2;
constexpr int PLANT_CARRIED_BLOCK = 3;
constexpr int PLANT_BEAM_BLOCK = 4;
/* The vertex stage's, with the trial's shade. */
constexpr int PLANT_SHADE_BLOCK = 5;

/* What a vertex stage hands on of the way it faces, and how the fragment stage takes it: the direction itself or, with
   the trial's shade, the shade of it under the open sky, which a plant always stands in. */
#define PLANT_FACING_OUT "#ifdef SHADE\n" SHADE_OUT "#else\nout vec3 v_normal;\n#endif\n"
#define PLANT_FACING                                                                                                   \
    "void hand_facing(vec3 way) {\n"                                                                                   \
    "#ifdef SHADE\n"                                                                                                   \
    "  v_shade = shade_open(normalize(way));\n"                                                                        \
    "#ifdef SHADE_PROOF\n"                                                                                             \
    "  v_turned = normalize(way);\n"                                                                                   \
    "#endif\n"                                                                                                         \
    "#else\n"                                                                                                          \
    "  v_normal = way;\n"                                                                                              \
    "#endif\n"                                                                                                         \
    "}\n"
#define PLANT_FACING_IN                                                                                                \
    "#ifdef SHADE\n" SHADE_IN "#define PLANT_FACING_HERE v_shade\n"                                                    \
    "#else\n"                                                                                                          \
    "in vec3 v_normal;\n"                                                                                              \
    "#define PLANT_FACING_HERE normalize(v_normal)\n"                                                                  \
    "#endif\n"

/* Hands the fragment stage the light of the world's blocks over the plant whose foot is at `foot` from the eye, as
   `PlantInstanceGpu` has it. */
#define PLANT_GLOW                                                                                                     \
    "flat out vec3 v_glow_at[2];\n"                                                                                    \
    "flat out vec2 v_glow[2];\n"                                                                                       \
    "void hand_glow(int i, vec3 foot, ivec4 glow) {\n"                                                                 \
    "  const float METRES = float(" PLANT_GLSL_VALUE(MORK_CHUNK_EDGE_METRES) ") / float(" PLANT_GLSL_VALUE(              \
        MORK_CHUNK_EDGE_VOXELS) " * " PLANT_GLSL_VALUE(MORK_PLANT_Q) ");\n"                                          \
    "  v_glow_at[i] = foot + vec3(glow.xyz) * METRES;\n"                                                               \
    "  v_glow[i] = vec2(glow.w % 16, glow.w / 16);\n"                                                                  \
    "}\n"

/* The turn of a plant's own frame. */
#define PLANT_YAW                                                                                                      \
    "mat3 plant_yaw(float turn) {\n"                                                                                   \
    "  float c = cos(turn), s = sin(turn);\n"                                                                          \
    "  return mat3(c, 0.0, -s, 0.0, 1.0, 0.0, s, 0.0, c);\n"                                                           \
    "}\n"

static const char *const PLANT_VS = "#version 430\n"
                                    "uniform mat4 view_proj;\n"
                                    "layout(location = 0) in vec3 position;\n"
                                    "layout(location = 1) in vec4 normal;\n"
                                    "layout(location = 2) in vec4 color;\n"
                                    "layout(location = 3) in vec4 place;\n"
                                    "layout(location = 4) in vec4 style;\n"
                                    "layout(location = 5) in ivec4 glow_a;\n"
                                    "layout(location = 6) in ivec4 glow_b;\n"
                                    PLANT_FACING_OUT
                                    "out vec3 v_color;\n"
                                    "out vec3 v_seen;\n" PLANT_GLOW PLANT_YAW PLANT_FACING
                                    "void main() {\n"
                                    "  hand_glow(0, place.xyz, glow_a);\n"
                                    "  hand_glow(1, place.xyz, glow_b);\n"
                                    "  mat3 yaw = plant_yaw(place.w);\n"
                                    "  vec3 from_foot = yaw * (position * style.x);\n"
                                    /* What lies about the foot follows the ground. */
                                    "  from_foot.y += (1.0 - color.a) * dot(from_foot.xz, style.yz);\n"
                                    "  vec3 seen = from_foot + place.xyz;\n"
                                    "  hand_facing(yaw * normal.xyz);\n"
                                    "  v_color = color.rgb;\n"
                                    "  v_seen = seen;\n"
                                    "  gl_Position = view_proj * vec4(seen, 1.0);\n"
                                    "}\n";

/* A crack lies in its rock's own faces, so it is drawn this much nearer about the eye, which leaves it at the same
   place in the picture. */
#define PLANT_CRACK_NEARER 0.999
/* Lines thinner than a pixel would break up into dots: they are drawn a pixel wide and as much fainter, and gone from
   afar. `pixels.x` is how many pixels a metre takes a metre away. */
static const char *const CRACK_VS =
    "#version 430\n"
    "uniform mat4 view_proj;\n"
    "uniform vec4 pixels;\n"
    "uniform vec4 colour;\n"
    "uniform vec4 stages[3];\n"
    "layout(location = 0) in vec3 position;\n"
    "layout(location = 1) in vec4 normal;\n"
    "layout(location = 2) in vec4 across;\n"
    "layout(location = 3) in vec4 place;\n"
    "layout(location = 4) in vec4 style;\n"
    "layout(location = 5) in ivec4 glow_a;\n"
    "layout(location = 6) in ivec4 glow_b;\n"
    PLANT_FACING_OUT
    "out vec3 v_seen;\n"
    "out float v_off;\n"
    "flat out vec3 v_colour;\n"
    "out vec2 v_line;\n" PLANT_GLOW PLANT_YAW PLANT_FACING
    "void main() {\n"
    "  hand_glow(0, place.xyz, glow_a);\n"
    "  hand_glow(1, place.xyz, glow_b);\n"
    "  mat3 yaw = plant_yaw(place.w);\n"
    "  vec4 look = stages[int(style.w) - 1];\n"
    "  vec3 middle = yaw * (position * style.x) + place.xyz;\n"
    "  float to_px = pixels.x / max(length(middle), 0.01);\n"
    "  float half_px = abs(across.w) * look.x * to_px;\n"
    /* Half a pixel more on each side, over which its edge fades. */
    "  float drawn_px = max(half_px, 0.5) + 0.5;\n"
    "  vec3 seen = (middle + yaw * across.xyz * (drawn_px / to_px)) * " PLANT_GLSL_VALUE(PLANT_CRACK_NEARER) ";\n"
    "  hand_facing(yaw * normal.xyz);\n"
    "  v_seen = seen;\n"
    "  v_off = sign(across.w) * drawn_px;\n"
    "  v_colour = colour.rgb;\n"
    "  v_line = vec2(drawn_px, look.y * min(2.0 * half_px, 1.0));\n"
    "  gl_Position = view_proj * vec4(seen, 1.0);\n"
    "}\n";

/* The line about the plant aimed at: the plant drawn again behind itself, once to each side, so that only its edge
   shows. */
constexpr int PLANT_LINE_SIDES = 8;
static const char *const LINE_VS =
    "#version 430\n"
    "uniform mat4 view_proj;\n"
    "uniform vec4 at;\n"
    "uniform vec4 look;\n"
    "uniform vec4 line;\n"
    "uniform ivec4 glow_a;\n"
    "uniform ivec4 glow_b;\n"
    "layout(location = 0) in vec3 position;\n"
    "layout(location = 1) in vec4 color;\n"
    PLANT_FACING_OUT
    "out vec3 v_color;\n"
    "out vec3 v_seen;\n" PLANT_GLOW PLANT_YAW PLANT_FACING
    /* How far behind the plant it lies, in metres: past every part of a trunk that is not its edge. */
    "const float BEHIND = 0.30;\n"
    "void main() {\n"
    "  hand_glow(0, at.xyz, glow_a);\n"
    "  hand_glow(1, at.xyz, glow_b);\n"
    "  vec3 seen = plant_yaw(at.w) * (position * line.x) + at.xyz;\n"
    "  seen *= 1.0 + BEHIND / max(length(seen), 0.01);\n"
    "  float turn = float(gl_InstanceID) * (6.28318530718 / 8.0);\n"
    "  hand_facing(vec3(0.0, 1.0, 0.0));\n"
    "  v_color = look.rgb;\n"
    "  v_seen = seen;\n"
    "  gl_Position = view_proj * vec4(seen, 1.0);\n"
    "  gl_Position.xy += vec2(cos(turn), sin(turn)) * line.yz * gl_Position.w;\n"
    /* What lies about the foot is no part of its outline. */
    "  if (color.a < 0.5) {\n"
    "    gl_Position = vec4(0.0, 0.0, -2.0, 1.0);\n"
    "  }\n"
    "}\n";

static const char *const PLANT_FS_HEAD = "#version 430\n" SKY_GLSL;
static const char *const PLANT_FS = PLANT_LIGHTING PLANT_FACING_IN
                                    "in vec3 v_color;\n"
                                    "in vec3 v_seen;\n"
                                    "layout(location = 0) out vec4 frag;\n"
                                    "void main() {\n"
                                    "#ifdef SHADE_PROOF\n"
                                    "  proof_way = v_turned;\n"
                                    "  proof_raw = curve.z;\n"
                                    "#endif\n"
                                    "  frag = vec4(plant_lit(v_color, PLANT_FACING_HERE, v_seen), 1.0);\n"
                                    "}\n";
static const char *const CRACK_FS = PLANT_LIGHTING PLANT_FACING_IN
                                    "in vec3 v_seen;\n"
                                    "in float v_off;\n"
                                    "flat in vec3 v_colour;\n"
                                    "in vec2 v_line;\n"
                                    "layout(location = 0) out vec4 frag;\n"
                                    "void main() {\n"
                                    "  float edge = clamp(v_line.x - abs(v_off), 0.0, 1.0);\n"
                                    "  frag = vec4(plant_lit(v_colour, PLANT_FACING_HERE, v_seen), edge * v_line.y);\n"
                                    "}\n";

static_assert(MORK_PLANT_GLOWS == 2, "the stages take a plant's glows by name");

typedef struct PlantUniforms {
    float view_proj[16];
} PlantUniforms;

typedef struct PlantCrackUniforms {
    float view_proj[16];
    float pixels[4];
    float colour[4];
    float stages[MORK_CRACK_STAGES][4];
} PlantCrackUniforms;

typedef struct PlantLineUniforms {
    float view_proj[16];
    /* The plant's `place`, as an instance has it. */
    float at[4];
    /* The line's colour, linear. */
    float look[4];
    /* The plant's scale, and how far the line reaches out of it across and up the picture, whose half is 1. */
    float line[4];
    /* The plant's `glows`, as an instance has them. */
    int32_t glow_a[4];
    int32_t glow_b[4];
} PlantLineUniforms;

constexpr size_t PLANT_FS_CAPACITY = 24576;

/* The fragment stage of `body`, which PLANT_LIGHTING lights, until the next is asked for. Null, after saying why on
   stderr, when it does not fit. */
static const char *lit_fragment(LightCheckShading check, const char *body)
{
    static char head[PLANT_FS_CAPACITY];
    static char fragment[PLANT_FS_CAPACITY];
    static char after[PLANT_FS_CAPACITY];
    const char *checked = light_check_head(head, sizeof head, PLANT_FS_HEAD, check);
    const char *beamed = beams_shader(after, sizeof after, false, body);
    return checked == nullptr || beamed == nullptr ? nullptr
                                                   : carried_shader(fragment, sizeof fragment, checked, beamed);
}

/* Makes `pass` of a shader whose vertex stage and attributes `shader` states and of a pipeline whose layout and
   blending `pipeline` states, what every pass has alike added to each. Left empty when the source does not fit. */
static void make_pass(PlantPass *pass, LightCheckShading check, const char *body, sg_shader_desc shader,
                      sg_pipeline_desc pipeline)
{
    *pass = (PlantPass){};
    shader.fragment_func.source = lit_fragment(check, body);
    static char vertex[PLANT_FS_CAPACITY];
    shader.vertex_func.source = daylight_vertex(vertex, sizeof vertex, &check.look, shader.vertex_func.source);
    if (shader.fragment_func.source == nullptr || shader.vertex_func.source == nullptr) {
        return;
    }
    if (check.look.shade) {
        shader.uniform_blocks[PLANT_SHADE_BLOCK] = (sg_shader_uniform_block){
            .stage = SG_SHADERSTAGE_VERTEX,
            .size = sizeof(ShadeUniforms),
            .glsl_uniforms = { SHADE_UNIFORMS },
        };
    }
    shader.uniform_blocks[PLANT_LIGHTING_BLOCK] = (sg_shader_uniform_block){
        .stage = SG_SHADERSTAGE_FRAGMENT,
        .size = sizeof(PlantLighting),
        .glsl_uniforms = {
            [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "sun" },
            [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "fog" },
            [2] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "shares" },
            [3] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "curve" },
        },
    };
    shader.uniform_blocks[PLANT_SKY_BLOCK] = sky_block(check.look.haze);
    shader.uniform_blocks[PLANT_CARRIED_BLOCK] = (sg_shader_uniform_block){
        .stage = SG_SHADERSTAGE_FRAGMENT,
        .size = sizeof(CarriedUniforms),
        .glsl_uniforms = { CARRIED_UNIFORMS(0) },
    };
    shader.uniform_blocks[PLANT_BEAM_BLOCK] = (sg_shader_uniform_block){
        .stage = SG_SHADERSTAGE_FRAGMENT,
        .size = sizeof(BeamUniforms),
        .glsl_uniforms = { BEAM_UNIFORMS },
    };
    shader.views[0].storage_buffer = (sg_shader_storage_buffer_view){
        .stage = SG_SHADERSTAGE_FRAGMENT, .readonly = true, .glsl_binding_n = CARRIED_BINDING,
    };
    shader.views[1].storage_buffer = (sg_shader_storage_buffer_view){
        .stage = SG_SHADERSTAGE_FRAGMENT, .readonly = true, .glsl_binding_n = BEAMS_BINDING,
    };
    pass->shader = sg_make_shader(&shader);
    pipeline.shader = pass->shader;
    pipeline.index_type = SG_INDEXTYPE_UINT32;
    pipeline.layout.buffers[0].stride = sizeof(PlantVertex);
    pipeline.color_count = check.on ? 3 : 1;
    pipeline.colors[0].pixel_format = WORLD_COLOUR_FORMAT;
    pipeline.depth.pixel_format = WORLD_DEPTH_FORMAT;
    pipeline.depth.compare = SG_COMPAREFUNC_LESS_EQUAL;
    pipeline.sample_count = 1;
    pipeline.face_winding = SG_FACEWINDING_CCW;
    if (check.on) {
        pipeline.colors[1].pixel_format = LIGHT_CHECK_FORMAT;
        pipeline.colors[2].pixel_format = LIGHT_CHECK_PART_FORMAT;
    }
    pass->pipeline = sg_make_pipeline(&pipeline);
}

/* What the passes that take a plant from the instances' buffer read, the third being a vertex's last word. */
#define PLANT_INSTANCED_ATTRS(third)                                                                                   \
    {                                                                                                                  \
        [0] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "position" },                                   \
        [1] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "normal" },                                     \
        [2] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = third },                                        \
        [3] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "place" },                                      \
        [4] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "style" },                                      \
        [5] = { .base_type = SG_SHADERATTRBASETYPE_SINT, .glsl_name = "glow_a" },                                      \
        [6] = { .base_type = SG_SHADERATTRBASETYPE_SINT, .glsl_name = "glow_b" },                                      \
    }
#define PLANT_INSTANCED_LAYOUT(third_format)                                                                           \
    {                                                                                                                  \
        .buffers[1] = { .stride = sizeof(PlantInstanceGpu), .step_func = SG_VERTEXSTEP_PER_INSTANCE },                 \
        .attrs = {                                                                                                     \
            [0] = { .buffer_index = 0, .offset = offsetof(PlantVertex, pos), .format = SG_VERTEXFORMAT_FLOAT3 },       \
            [1] = { .buffer_index = 0, .offset = offsetof(PlantVertex, normal), .format = SG_VERTEXFORMAT_BYTE4N },    \
            [2] = { .buffer_index = 0, .offset = offsetof(PlantVertex, color), .format = third_format },               \
            [3] = { .buffer_index = 1, .offset = offsetof(PlantInstanceGpu, place), .format = SG_VERTEXFORMAT_FLOAT4 }, \
            [4] = { .buffer_index = 1, .offset = offsetof(PlantInstanceGpu, style), .format = SG_VERTEXFORMAT_FLOAT4 }, \
            [5] = { .buffer_index = 1, .offset = offsetof(PlantInstanceGpu, glows[0]), .format = SG_VERTEXFORMAT_SHORT4 }, \
            [6] = { .buffer_index = 1, .offset = offsetof(PlantInstanceGpu, glows[1]), .format = SG_VERTEXFORMAT_SHORT4 }, \
        },                                                                                                             \
    }

static void make_solid_pass(PlantPass *pass, LightCheckShading check)
{
    sg_shader_desc shader = {
        .vertex_func.source = PLANT_VS,
        .attrs = PLANT_INSTANCED_ATTRS("color"),
        .uniform_blocks[0] = {
            .stage = SG_SHADERSTAGE_VERTEX,
            .size = sizeof(PlantUniforms),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_MAT4, .glsl_name = "view_proj" },
            },
        },
        .label = "plant shader",
    };
    sg_pipeline_desc pipeline = {
        .layout = PLANT_INSTANCED_LAYOUT(SG_VERTEXFORMAT_USHORT4N),
        .depth.write_enabled = true,
        .cull_mode = SG_CULLMODE_BACK,
        .label = "plant pipeline",
    };
    make_pass(pass, check, PLANT_FS, shader, pipeline);
}

static void make_crack_pass(PlantPass *pass, LightCheckShading check)
{
    sg_shader_desc shader = {
        .vertex_func.source = CRACK_VS,
        .attrs = PLANT_INSTANCED_ATTRS("across"),
        .uniform_blocks[0] = {
            .stage = SG_SHADERSTAGE_VERTEX,
            .size = sizeof(PlantCrackUniforms),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_MAT4, .glsl_name = "view_proj" },
                [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "pixels" },
                [2] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "colour" },
                [3] = { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = MORK_CRACK_STAGES, .glsl_name = "stages" },
            },
        },
        .label = "plant crack shader",
    };
    sg_pipeline_desc pipeline = {
        .layout = PLANT_INSTANCED_LAYOUT(SG_VERTEXFORMAT_SHORT4N),
        .colors[0].blend = {
            .enabled = true,
            .src_factor_rgb = SG_BLENDFACTOR_SRC_ALPHA,
            .dst_factor_rgb = SG_BLENDFACTOR_ONE_MINUS_SRC_ALPHA,
            .src_factor_alpha = SG_BLENDFACTOR_ZERO,
            .dst_factor_alpha = SG_BLENDFACTOR_ONE,
        },
        .label = "plant crack pipeline",
    };
    if (check.on) {
        /* The rock under it is what a light check judges. */
        pipeline.colors[1].write_mask = pipeline.colors[2].write_mask = SG_COLORMASK_NONE;
    }
    make_pass(pass, check, CRACK_FS, shader, pipeline);
}

static void make_line_pass(PlantPass *pass, LightCheckShading check)
{
    sg_shader_desc shader = {
        .vertex_func.source = LINE_VS,
        .attrs = {
            [0] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "position" },
            [1] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "color" },
        },
        .uniform_blocks[0] = {
            .stage = SG_SHADERSTAGE_VERTEX,
            .size = sizeof(PlantLineUniforms),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_MAT4, .glsl_name = "view_proj" },
                [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "at" },
                [2] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "look" },
                [3] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "line" },
                [4] = { .type = SG_UNIFORMTYPE_INT4, .glsl_name = "glow_a" },
                [5] = { .type = SG_UNIFORMTYPE_INT4, .glsl_name = "glow_b" },
            },
        },
        .label = "plant line shader",
    };
    sg_pipeline_desc pipeline = {
        .layout.attrs = {
            [0] = { .buffer_index = 0, .offset = offsetof(PlantVertex, pos), .format = SG_VERTEXFORMAT_FLOAT3 },
            [1] = { .buffer_index = 0, .offset = offsetof(PlantVertex, color), .format = SG_VERTEXFORMAT_USHORT4N },
        },
        .depth.write_enabled = true,
        .cull_mode = SG_CULLMODE_BACK,
        .label = "plant line pipeline",
    };
    make_pass(pass, check, PLANT_FS, shader, pipeline);
}

/* Lets go of all that opening makes, and keeps how the plants are to look. */
static void close_gpu(PlantsRenderer *renderer)
{
    sg_destroy_buffer(renderer->instances);
    sg_destroy_buffer(renderer->indices);
    sg_destroy_buffer(renderer->vertices);
    renderer->instances = renderer->indices = renderer->vertices = (sg_buffer){};
    PlantPass *passes[] = { &renderer->solid, &renderer->cracks, &renderer->line };
    for (size_t i = 0; i < sizeof passes / sizeof *passes; i++) {
        sg_destroy_pipeline(passes[i]->pipeline);
        sg_destroy_shader(passes[i]->shader);
        *passes[i] = (PlantPass){};
    }
    plants_scene_shutdown(&renderer->scene);
    renderer->gpu_ready = false;
}

bool plants_render_open(PlantsRenderer *renderer)
{
    if (renderer->gpu_ready) {
        return true;
    }
    if (!gpu_errors_clear(gpu_next_error)) {
        fprintf(stderr, "plants: the GPU context is lost or stays in error\n");
        return false;
    }
    if (!plants_mesh_table_embedded(&renderer->meshes) || !plants_scene_open(&renderer->scene)) {
        return false;
    }
    make_solid_pass(&renderer->solid, renderer->check);
    make_crack_pass(&renderer->cracks, renderer->check);
    make_line_pass(&renderer->line, renderer->check);
    renderer->vertices = sg_make_buffer(&(sg_buffer_desc){
        .data = { renderer->meshes.vertices, (size_t)renderer->meshes.vertex_count * sizeof(PlantVertex) },
        .label = "plant mesh vertices",
    });
    renderer->indices = sg_make_buffer(&(sg_buffer_desc){
        .data = { renderer->meshes.indices, (size_t)renderer->meshes.index_count * sizeof(uint32_t) },
        .usage.index_buffer = true,
        .label = "plant mesh indices",
    });
    renderer->instances = sg_make_buffer(&(sg_buffer_desc){
        .size = sizeof renderer->scene.store->sorted,
        .usage.write_transient = true,
        .label = "plant instances",
    });
    bool refused = sg_query_pipeline_state(renderer->solid.pipeline) != SG_RESOURCESTATE_VALID
                || sg_query_pipeline_state(renderer->cracks.pipeline) != SG_RESOURCESTATE_VALID
                || sg_query_pipeline_state(renderer->line.pipeline) != SG_RESOURCESTATE_VALID
                || sg_query_buffer_state(renderer->indices) != SG_RESOURCESTATE_VALID
                || sg_query_buffer_state(renderer->vertices) != SG_RESOURCESTATE_VALID
                || sg_query_buffer_state(renderer->instances) != SG_RESOURCESTATE_VALID;
    if (gpu_errors_failed(gpu_next_error) || refused) {
        fprintf(stderr, "plants: the GPU refused the pipeline or buffers\n");
        close_gpu(renderer);
        return false;
    }
    renderer->gpu_ready = true;
    return true;
}

bool plants_render_init(PlantsRenderer *renderer, const MorkViewSettings *view, const MorkUiLook *look,
                        LightCheckShading check, bool faceted)
{
    *renderer = (PlantsRenderer){};
    const float *sun = view->sun_direction;
    renderer->lighting = (PlantLighting){
        .sun = { sun[0], sun[1], sun[2], 0.0f },
        .shares = { view->actor_sun_share, view->actor_sky_below_share, view->actor_sky_above_share },
        .curve = light_curve(view, 0.0f),
    };
    const MorkCrackLook *cracks = &look->cracks;
    for (int channel = 0; channel < 3; channel++) {
        renderer->crack_look.colour[channel] = linear(cracks->colour[channel]);
    }
    for (int stage = 0; stage < MORK_CRACK_STAGES; stage++) {
        renderer->crack_look.stages[stage][0] = 0.5f * cracks->stages[stage].width_m;
        renderer->crack_look.stages[stage][1] = cracks->stages[stage].opacity;
    }
    renderer->mark = look->crosshair.plant_mark;
    renderer->mark.shown = look->crosshair.shown != 0u && renderer->mark.shown != 0u;
    renderer->check = check;
    return !faceted || plants_render_open(renderer);
}

void plants_render_reset(PlantsRenderer *renderer)
{
    plants_scene_reset(&renderer->scene);
}

void plants_render_shutdown(PlantsRenderer *renderer)
{
    close_gpu(renderer);
    *renderer = (PlantsRenderer){};
}

bool plants_render_upload(PlantsRenderer *renderer, MorkCore *core, const Camera *camera, float aspect, bool faceted,
                          bool fetch_from_core)
{
    if (!faceted) {
        return plants_scene_prepare(&renderer->scene, nullptr, nullptr, camera, aspect, false, false);
    }
    if (!renderer->gpu_ready) {
        fprintf(stderr, "plants: a frame was asked for before the renderer was opened\n");
        return false;
    }
    if (!plants_scene_prepare(&renderer->scene, core, &renderer->meshes, camera, aspect, true, fetch_from_core)) {
        return false;
    }
    uint32_t instances = renderer->scene.struck_first + renderer->scene.struck_count;
    if (instances > 0u) {
        sg_write_buffer_transient(&(sg_write_buffer_desc){
            .src.data = { renderer->scene.store->sorted,
                          (size_t)instances * sizeof(PlantInstanceGpu) },
            .dst.buffer = renderer->instances,
        });
    }
    return true;
}

/* The world a frame's passes are all lit by. */
typedef struct PlantSurroundings {
    const SkyUniforms *sky;
    const CarriedLights *carried;
    const CarriedUniforms *seen;
    const BeamLights *beams;
    const BeamUniforms *beamed;
    const ShadeUniforms *shade;
} PlantSurroundings;

static void apply_pass(const PlantsRenderer *renderer, const PlantPass *pass, const PlantSurroundings *around)
{
    const sg_range sky = sky_range(around->sky);
    const CarriedUniforms *seen = around->seen;
    const BeamUniforms *beamed = around->beamed;
    const ShadeUniforms *shade = around->shade;
    sg_apply_pipeline(pass->pipeline);
    sg_apply_uniforms(PLANT_LIGHTING_BLOCK, &SG_RANGE(renderer->lighting));
    sg_apply_uniforms(PLANT_SKY_BLOCK, &sky);
    sg_apply_uniforms(PLANT_CARRIED_BLOCK, &(sg_range){ seen, sizeof *seen });
    sg_apply_uniforms(PLANT_BEAM_BLOCK, &(sg_range){ beamed, sizeof *beamed });
    if (shade != nullptr) {
        sg_apply_uniforms(PLANT_SHADE_BLOCK, &(sg_range){ shade, sizeof *shade });
    }
}

/* Binds the meshes, and the instances from the `first` on. */
static void bind_instances(const PlantsRenderer *renderer, uint32_t first, const PlantSurroundings *around)
{
    sg_apply_bindings(&(sg_bindings){
        .vertex_buffers = { renderer->vertices, renderer->instances },
        .vertex_buffer_offsets = { [1] = (int)((size_t)first * sizeof(PlantInstanceGpu)) },
        .index_buffer = renderer->indices,
        .views = { around->carried->grids_view, around->beams->boxes_view },
    });
}

/* Whether there was anything of it to draw. */
static bool draw_range(PlantMeshRange range, uint32_t instances)
{
    if (range.count == 0u) {
        return false;
    }
    sg_draw((int)range.first, (int)range.count, (int)instances);
    return true;
}

/* The plants whole, and what is left of the struck trees, whose number it returns. */
static uint32_t draw_solids(const PlantsRenderer *renderer, const PlantUniforms *placed, const PlantSurroundings *around)
{
    PlantUniforms uniforms = *placed;
    const PlantScene *scene = &renderer->scene;
    apply_pass(renderer, &renderer->solid, around);
    sg_apply_uniforms(0, &SG_RANGE(uniforms));
    for (uint32_t b = 0; b < PLANTS_BUCKETS; b++) {
        const PlantBucketRange *range = &scene->ranges[b];
        if (range->count == 0u) {
            continue;
        }
        bind_instances(renderer, range->first, around);
        draw_range(renderer->meshes.entries[b].mesh, range->count);
    }
    uint32_t broken = 0;
    for (uint32_t i = 0; i < scene->struck_count; i++) {
        if (scene->struck[i].tree) {
            bind_instances(renderer, scene->struck_first + i, around);
            draw_range(scene->struck[i].rest, 1u);
            broken += draw_range(scene->struck[i].wound, 1u) ? 1u : 0u;
        }
    }
    return broken;
}

/* The line about the plant aimed at. False when there is none to draw. */
static bool draw_line(const PlantsRenderer *renderer, const PlantUniforms *placed, float aspect, float height_px,
                      const PlantSurroundings *around)
{
    const PlantAimed *aimed = &renderer->scene.aimed;
    if (renderer->mark.shown == 0u || aimed->parts[0].count == 0u) {
        return false;
    }
    /* A pixel is this much of the picture's height, which is 2 across. */
    float up = 2.0f * renderer->mark.line_px / height_px;
    PlantLineUniforms line = { .line = { aimed->at.style[0], up / aspect, up } };
    memcpy(line.view_proj, placed->view_proj, sizeof line.view_proj);
    memcpy(line.at, aimed->at.place, sizeof line.at);
    for (int channel = 0; channel < 3; channel++) {
        line.look[channel] = linear(renderer->mark.line_colour[channel]);
    }
    for (int k = 0; k < 4; k++) {
        line.glow_a[k] = aimed->at.glows[0][k];
        line.glow_b[k] = aimed->at.glows[1][k];
    }
    apply_pass(renderer, &renderer->line, around);
    sg_apply_uniforms(0, &SG_RANGE(line));
    sg_apply_bindings(&(sg_bindings){
        .vertex_buffers = { renderer->vertices },
        .index_buffer = renderer->indices,
        .views = { around->carried->grids_view, around->beams->boxes_view },
    });
    bool drawn = draw_range(aimed->parts[0], (uint32_t)PLANT_LINE_SIDES);
    return draw_range(aimed->parts[1], (uint32_t)PLANT_LINE_SIDES) || drawn;
}

/* The cracks over the struck rocks, whose number it returns. */
static uint32_t draw_cracks(const PlantsRenderer *renderer, const PlantUniforms *placed, float metre_px,
                        const PlantSurroundings *around)
{
    const PlantScene *scene = &renderer->scene;
    bool applied = false;
    uint32_t cracked = 0;
    for (uint32_t i = 0; i < scene->struck_count; i++) {
        if (scene->struck[i].tree) {
            continue;
        }
        if (!applied) {
            PlantCrackUniforms cracks = { .pixels = { metre_px } };
            memcpy(cracks.view_proj, placed->view_proj, sizeof cracks.view_proj);
            memcpy(cracks.colour, renderer->crack_look.colour, sizeof cracks.colour);
            memcpy(cracks.stages, renderer->crack_look.stages, sizeof cracks.stages);
            apply_pass(renderer, &renderer->cracks, around);
            sg_apply_uniforms(0, &SG_RANGE(cracks));
            applied = true;
        }
        bind_instances(renderer, scene->struck_first + i, around);
        cracked += draw_range(scene->struck[i].wound, 1u) ? 1u : 0u;
    }
    return cracked;
}

PlantsMarked plants_render_draw(const PlantsRenderer *renderer, const Camera *camera, float aspect, float height_px,
                                const SkyUniforms *sky, const CarriedLights *carried, const CarriedUniforms *seen,
                                const BeamLights *beams, const BeamUniforms *beamed, const ShadeUniforms *shade)
{
    if (!renderer->gpu_ready || renderer->scene.frame_instances == 0u) {
        return (PlantsMarked){};
    }
    gpu_span_begin(GPU_SPAN_PLANTS);
    PlantSurroundings around = { sky, carried, seen, beams, beamed, shade };
    PlantUniforms placed = {};
    camera_view_projection(camera, aspect, placed.view_proj);
    PlantsMarked drawn = { .struck = draw_solids(renderer, &placed, &around) };
    drawn.aimed = draw_line(renderer, &placed, aspect, height_px, &around);
    drawn.struck += draw_cracks(renderer, &placed, 0.5f * height_px / tanf(0.5f * camera->fov_y), &around);
    gpu_span_end(GPU_SPAN_PLANTS);
    return drawn;
}

void plants_marked_count(PlantsMarkedSpread *spread, PlantsMarked drawn)
{
    if (spread->frames++ == 0 || drawn.struck < spread->fewest_struck) {
        spread->fewest_struck = drawn.struck;
    }
    if (drawn.struck > spread->most_struck) {
        spread->most_struck = drawn.struck;
    }
    spread->aimed_frames += drawn.aimed ? 1u : 0u;
}

void plants_marked_report(const PlantsMarkedSpread *spread)
{
    if (spread->frames == 0) {
        return;
    }
    printf("struck: %" PRIu32 " to %" PRIu32 " plants, one aimed at in %" PRIu64 " of %" PRIu64 " frames\n",
           spread->fewest_struck, spread->most_struck, spread->aimed_frames, spread->frames);
    fflush(stdout);
}
