#include "plants_render.h"

#include <stddef.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

#include "gpu.h"
#include "gpu_errors.h"
#include "plants_trial.h"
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


/* The trial's struck plant (plants_trial.h), drawn on its own, so that the other plants' shader stays as it is.
   Its cracks are the blocks' (crack_pattern.c) worked out in the fragment stage over a grid without a voxel's
   borders: a point thrown in each cell, the walls between the cells nearest them, a wall drawn when its number is
   below the share there, and the same again at half the size within each cell. */
static const char *const STRUCK_VS = "#version 430\n"
                                     "uniform mat4 view_proj;\n"
                                     "uniform vec4 place;\n"
                                     "uniform vec4 style;\n"
                                     /* The ground's rise along x and z, under what lies on it. */
                                     "uniform vec4 ground;\n"
                                     /* The line's reach in clip space across and up, how far behind the plant it
                                        lies in metres, and whether this is the line. */
                                     "uniform vec4 line;\n"
                                     "layout(location = 0) in vec3 position;\n"
                                     "layout(location = 1) in vec3 normal;\n"
                                     "layout(location = 2) in vec4 color;\n"
                                     "out vec3 v_normal;\n"
                                     "out vec3 v_color;\n"
                                     "out vec3 v_seen;\n"
                                     "out vec3 v_own;\n"
                                     "flat out vec3 v_own_normal;\n"
                                     "flat out float v_lies;\n"
                                     "out float v_wound_rel;\n"
                                     "void main() {\n"
                                     "  float c = cos(place.w), s = sin(place.w);\n"
                                     "  mat3 yaw = mat3(c, 0.0, -s, 0.0, 1.0, 0.0, s, 0.0, c);\n"
                                     "  vec3 turned = yaw * (position * style.x);\n"
                                     "  v_lies = color.a < 0.5 ? 1.0 : 0.0;\n"
                                     "  turned.y += v_lies * dot(turned.xz, ground.xy);\n"
                                     "  vec3 seen = turned + place.xyz;\n"
                                     "  float edge_step = style.w > 0.0\n"
                                     "    ? (normal.x * " PLANT_GLSL_VALUE(PLANTS_TRUNK_EDGE_X)
                                     " - normal.z * " PLANT_GLSL_VALUE(PLANTS_TRUNK_EDGE_Z) ")\n"
                                     "    : (normal.x * " PLANT_GLSL_VALUE(PLANTS_ROCK_EDGE_X)
                                     " - normal.z * " PLANT_GLSL_VALUE(PLANTS_ROCK_EDGE_Z) ") * style.y;\n"
                                     "  v_normal = yaw * normal;\n"
                                     "  v_color = color.rgb;\n"
                                     "  v_seen = seen;\n"
                                     "  v_own = position * style.x;\n"
                                     "  v_own_normal = normal;\n"
                                     "  v_wound_rel = position.y * style.x + edge_step - style.y;\n"
                                     "  gl_Position = view_proj * vec4(seen, 1.0);\n"
                                     "  if (line.w > 0.5) {\n"
                                     "    gl_Position = view_proj * vec4(seen + normalize(seen) * line.z, 1.0);\n"
                                     "    float a = float(gl_InstanceID) * 0.7853982;\n"
                                     "    gl_Position.xy += vec2(cos(a), sin(a)) * line.xy * gl_Position.w;\n"
                                     "    if (v_lies > 0.5) { gl_Position = vec4(2.0, 2.0, 2.0, 1.0); }\n"
                                     "  }\n"
                                     "}\n";

static const char *const STRUCK_FS_CRACKS =
    "in vec3 v_normal;\n"
    "in vec3 v_color;\n"
    "in vec3 v_seen;\n"
    "in vec3 v_own;\n"
    "flat in vec3 v_own_normal;\n"
    "flat in float v_lies;\n"
    "in float v_wound_rel;\n"
    "layout(location = 0) out vec4 frag;\n"
    /* The blows' middle in the plant's own frame and how far their cracks reach, and the way they come from. */
    "uniform vec4 blow;\n"
    "uniform vec4 blow_from;\n"
    /* The share of walls drawn at the blows, a line's half width there, its opacity, and the share of the second
       set. */
    "uniform vec4 crack_look;\n"
    /* A cell's size, and the share of its width a line keeps at the end of the reach. */
    "uniform vec4 crack_cell;\n"
    "uniform vec4 crack_colour;\n"
    /* Today's marks: the band's half height, the grey; then the brightening's factor and lift. */
    "uniform vec4 mark;\n"
    /* The line's colour, and whether this is the line. */
    "uniform vec4 line_colour;\n"
    "uint mixed(uint x) {\n"
    "  x ^= x >> 16; x *= 0x7feb352du; x ^= x >> 15; x *= 0x846ca68bu; x ^= x >> 16;\n"
    "  return x;\n"
    "}\n"
    "uint cell_hash(ivec3 cell, uint salt) {\n"
    "  return mixed(mixed(mixed(uint(cell.x) + salt) ^ uint(cell.y) * 19349663u) ^ uint(cell.z) * 83492791u);\n"
    "}\n"
    "float thrown(uint h) { return float(mixed(h) >> 8) / 16777216.0; }\n"
    "vec3 seed_of(ivec3 cell, uint salt) {\n"
    "  uint h = cell_hash(cell, salt);\n"
    "  return vec3(cell) + 0.1 + 0.8 * vec3(thrown(h ^ 1u), thrown(h ^ 2u), thrown(h ^ 3u));\n"
    "}\n"
    /* How far a point of the plant lies from the blows: the far side of them counts more, so that what shows is on
       the side they come from. */
    "float blow_away(vec3 p) {\n"
    "  vec3 d = p - blow.xyz;\n"
    "  float behind = max(-dot(d, blow_from.xyz), 0.0);\n"
    "  return length(d) + behind * blow_from.w;\n"
    "}\n"
    "float shown(float away) { return clamp(1.0 - away / blow.w, 0.0, 1.0); }\n";

static const char *const STRUCK_FS_LINES =
    /* The cell of `q` among those of `salt`, and how far `q` lies along the face from the nearest wall drawn, in
       metres: `size` a cell's, `from` where the cells' frame lies in the plant's own. */
    "float walls_away(vec3 q, vec3 size, vec3 from, uint salt, float share, bool spined, out ivec3 cell, out vec3 seed) {\n"
    "  ivec3 base = ivec3(floor(q));\n"
    "  float nearest = 1e9;\n"
    "  for (int k = 0; k < 27; k++) {\n"
    "    ivec3 c = base + ivec3(k % 3, k / 3 % 3, k / 9) - 1;\n"
    "    vec3 s = seed_of(c, salt);\n"
    "    float d = dot(q - s, q - s);\n"
    "    if (d < nearest) { nearest = d; cell = c; seed = s; }\n"
    "  }\n"
    "  float away = 1e9;\n"
    "  vec3 n = v_own_normal;\n"
    "  for (int k = 0; k < 125; k++) {\n"
    "    ivec3 c = cell + ivec3(k % 5, k / 5 % 5, k / 25) - 2;\n"
    "    if (c == cell) { continue; }\n"
    "    vec3 s = seed_of(c, salt);\n"
    "    vec3 apart = s - seed;\n"
    "    vec3 middle = 0.5 * (s + seed);\n"
    "    float number = thrown(cell_hash(cell, salt) + cell_hash(c, salt));\n"
    "    float here = shown(blow_away(from + middle * size));\n"
    "    if (number >= share * here) { continue; }\n"
    "    vec3 a = apart / size;\n"
    "    vec3 run = a - n * dot(n, a);\n"
    "    away = min(away, dot(middle - q, apart) / max(length(run), 0.06 * length(a)));\n"
    "  }\n"
    "  return away;\n"
    "}\n"
    "vec3 struck_cracked(vec3 albedo) {\n"
    "  float here = shown(blow_away(v_own));\n"
    "  if (crack_look.x <= 0.0 || here <= 0.0 || v_lies > 0.5) { return albedo; }\n"
    "  vec3 size = crack_cell.xyz;\n"
    "  vec3 from = blow.xyz - 0.5 * size;\n"
    "  ivec3 cell; vec3 seed;\n"
    "  float away = walls_away((v_own - from) / size, size, from, 11u, crack_look.x, true, cell, seed);\n"
    "  if (crack_look.w > 0.0) {\n"
    "    ivec3 inner; vec3 inner_seed;\n"
    "    vec3 half_size = 0.5 * size;\n"
    "    vec3 inner_from = from + seed * size - 0.5 * half_size;\n"
    "    away = min(away, walls_away((v_own - inner_from) / half_size, half_size, inner_from, cell_hash(cell, 5u),\n"
    "                                crack_look.w, false, inner, inner_seed));\n"
    "  }\n"
    "  float wide = crack_look.y * mix(crack_cell.w, 1.0, here);\n"
    "  float pixel = max(max(length(dFdx(v_own)), length(dFdy(v_own))), 1e-5);\n"
    "  float covered = clamp((wide - away) / pixel + 0.5, 0.0, min(2.0 * wide / pixel, 1.0));\n"
    "  return mix(albedo, crack_colour.rgb, covered * crack_look.z);\n"
    "}\n";

static const char *const STRUCK_FS_MAIN =
    "void main() {\n"
    "  if (line_colour.a > 0.5) {\n"
    "    frag = vec4(plant_lit(line_colour.rgb, vec3(0.0, 1.0, 0.0), v_seen), 1.0);\n"
    "    return;\n"
    "  }\n"
    "  vec3 albedo = plant_albedo(v_color, v_wound_rel, mark.x, mark.y);\n"
    "  if (v_color.r >= v_color.g) { albedo = struck_cracked(albedo); }\n"
    "  if (v_lies < 0.5) { albedo = albedo * mark.z + mark.w; }\n"
    "  frag = vec4(plant_lit(albedo, normalize(v_normal), v_seen), 1.0);\n"
    "}\n";

typedef struct StruckPlacement {
    float view_proj[16];
    float place[4];
    float style[4];
    float ground[4];
    float line[4];
} StruckPlacement;

typedef struct StruckLook {
    float blow[4];
    float blow_from[4];
    float crack_look[4];
    float crack_cell[4];
    float crack_colour[4];
    float mark[4];
    float line_colour[4];
} StruckLook;

constexpr int STRUCK_LOOK_BLOCK = 5;

constexpr size_t PLANT_FS_CAPACITY = 32768;

typedef struct PlantUniforms {
    float view_proj[16];
} PlantUniforms;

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

/* The struck plant's pipeline, over the plants' own vertex layout without the instances. */
static sg_pipeline make_struck_pipeline(LightCheckShading check, sg_shader *shader)
{
    static char main_of[PLANT_FS_CAPACITY];
    static char head[PLANT_FS_CAPACITY];
    static char fragment[PLANT_FS_CAPACITY];
    static char after[PLANT_FS_CAPACITY];
    snprintf(main_of, sizeof main_of, "%s%s%s%s", PLANT_LIGHTING, STRUCK_FS_CRACKS, STRUCK_FS_LINES, STRUCK_FS_MAIN);
    const char *checked = light_check_head(head, sizeof head, PLANT_FS_HEAD, check);
    const char *beamed = beams_shader(after, sizeof after, false, main_of);
    const char *source =
        checked == nullptr || beamed == nullptr ? nullptr : carried_shader(fragment, sizeof fragment, checked, beamed);
    if (source == nullptr) {
        return (sg_pipeline){};
    }
    *shader = sg_make_shader(&(sg_shader_desc){
        .vertex_func.source = STRUCK_VS,
        .fragment_func.source = source,
        .attrs = {
            [0] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "position" },
            [1] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "normal" },
            [2] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "color" },
        },
        .uniform_blocks[0] = {
            .stage = SG_SHADERSTAGE_VERTEX,
            .size = sizeof(StruckPlacement),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_MAT4, .glsl_name = "view_proj" },
                [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "place" },
                [2] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "style" },
                [3] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "ground" },
                [4] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "line" },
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
        .uniform_blocks[STRUCK_LOOK_BLOCK] = {
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .size = sizeof(StruckLook),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "blow" },
                [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "blow_from" },
                [2] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "crack_look" },
                [3] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "crack_cell" },
                [4] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "crack_colour" },
                [5] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "mark" },
                [6] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "line_colour" },
            },
        },
        .views[0].storage_buffer = {
            .stage = SG_SHADERSTAGE_FRAGMENT, .readonly = true, .glsl_binding_n = CARRIED_BINDING,
        },
        .views[1].storage_buffer = {
            .stage = SG_SHADERSTAGE_FRAGMENT, .readonly = true, .glsl_binding_n = BEAMS_BINDING,
        },
        .label = "struck plant shader",
    });
    return sg_make_pipeline(&(sg_pipeline_desc){
        .shader = *shader,
        .layout = {
            .buffers[0] = { .stride = sizeof(PlantVertex) },
            .attrs = {
                [0] = { .offset = offsetof(PlantVertex, pos), .format = SG_VERTEXFORMAT_FLOAT3 },
                [1] = { .offset = offsetof(PlantVertex, normal), .format = SG_VERTEXFORMAT_FLOAT3 },
                [2] = { .offset = offsetof(PlantVertex, color), .format = SG_VERTEXFORMAT_FLOAT4 },
            },
        },
        .colors[0].pixel_format = WORLD_COLOUR_FORMAT,
        .depth = { .pixel_format = WORLD_DEPTH_FORMAT, .compare = SG_COMPAREFUNC_LESS_EQUAL, .write_enabled = true },
        .sample_count = 1,
        .cull_mode = SG_CULLMODE_BACK,
        .face_winding = SG_FACEWINDING_CCW,
        .label = "struck plant pipeline",
    });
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
    if (plants_trial.on) {
        renderer->struck_pipeline = make_struck_pipeline(renderer->check, &renderer->struck_shader);
        if (plants_trial.vertex_count > 0) {
            renderer->broken_vertices = sg_make_buffer(&(sg_buffer_desc){
                .data = { plants_trial.vertices, (size_t)plants_trial.vertex_count * sizeof(PlantVertex) },
                .label = "broken plant vertices",
            });
        }
        if (sg_query_pipeline_state(renderer->struck_pipeline) != SG_RESOURCESTATE_VALID) {
            fprintf(stderr, "plants: the GPU refused the struck plant's pipeline\n");
            return false;
        }
    }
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
    sg_destroy_buffer(renderer->broken_vertices);
    sg_destroy_pipeline(renderer->struck_pipeline);
    sg_destroy_shader(renderer->struck_shader);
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

/* The look of the shot's choice at its stage. */
static StruckLook struck_look(const PlantsTrialShot *shot, const PlantMeshEntry *mesh, bool tree, float scale,
                              uint8_t shape)
{
    /* The blocks' cracks (content/local/look.ts): their colour, linear, and their stages' opacity and half width. */
    static const float OPACITY[4] = { 0.0f, 0.80f, 0.88f, 0.95f };
    static const float HALF_WIDTH_M[4] = { 0.0f, 0.007f, 0.010f, 0.015f };
    static const float SHARE[4] = { 0.0f, 1.70f, 1.90f, 2.20f };
    static const float SECOND[4] = { 0.0f, 0.0f, 0.55f, 1.30f };
    static const float REACH_TREE_M[4] = { 1.0f, 0.62f, 0.95f, 1.45f };
    static const float REACH_ROCK[4] = { 1.0f, 0.70f, 1.15f, 1.80f };
    StruckLook look = {
        .crack_colour = { 0.000489f, 0.000260f, 0.000174f },
        .mark = { 0.0f, (shot->aim & PLANTS_TRIAL_AIM_GREY) != 0 ? 1.0f : 0.0f,
                  (shot->aim & PLANTS_TRIAL_AIM_BRIGHT) != 0 ? 1.45f : 1.0f,
                  (shot->aim & PLANTS_TRIAL_AIM_BRIGHT) != 0 ? 0.012f : 0.0f },
    };
    if (shot->choice == PLANTS_TRIAL_TODAY) {
        look.mark[0] = plants_wound_signed_half(shape, mesh->max_y, scale, (uint8_t)shot->stage);
    }
    float at[3], from[3];
    plants_trial_blow(mesh, at, from);
    memcpy(look.blow, at, sizeof at);
    memcpy(look.blow_from, from, sizeof from);
    bool cracks = shot->choice == PLANTS_TRIAL_CRACKS || (!tree && shot->choice != PLANTS_TRIAL_TODAY);
    if (shot->stage == 0 || !cracks) {
        look.blow[3] = 1.0f;
        return look;
    }
    bool own = shot->choice == PLANTS_TRIAL_CRACKS;
    float size = tree ? 1.0f : mesh->radius * scale;
    look.blow[3] = tree ? REACH_TREE_M[shot->stage] : REACH_ROCK[shot->stage] * size;
    look.blow_from[3] = tree ? 1.5f : 0.6f;
    look.crack_look[0] = SHARE[shot->stage] * (own ? 1.0f : 0.34f);
    look.crack_look[1] = HALF_WIDTH_M[shot->stage] * (own ? 1.0f : 0.8f) * (tree || size > 1.0f ? 1.0f : 0.6f);
    look.crack_look[2] = OPACITY[shot->stage];
    look.crack_look[3] = own ? SECOND[shot->stage] : 0.0f;
    float cell = tree ? 0.28f : fmaxf(0.42f * size, 0.30f);
    look.crack_cell[0] = cell;
    look.crack_cell[1] = tree ? 0.50f : cell;
    look.crack_cell[2] = cell;
    look.crack_cell[3] = 0.35f;
    return look;
}

void plants_render_struck(const PlantsRenderer *renderer, const Camera *camera, float aspect, const float pixel[static 2],
                          bool line, const SkyUniforms *sky, const CarriedLights *carried,
                          const CarriedUniforms *seen, const BeamLights *beams, const BeamUniforms *beamed)
{
    const PlantsTrialShot *shot = plants_trial_shot();
    if (!renderer->gpu_ready || shot == nullptr || !plants_trial.struck.found
        || (line && (shot->aim & (PLANTS_TRIAL_AIM_LINE | PLANTS_TRIAL_AIM_DARK_LINE)) == 0)) {
        return;
    }
    uint8_t shape = plants_trial.struck.shape;
    const PlantInstanceGpu *instance = &plants_trial.struck.instance;
    const PlantMeshEntry *full = &renderer->meshes.entries[(size_t)shape * PLANTS_FORMS];
    const PlantMeshEntry *whole = full + (plants_trial.struck.far ? 1 : 0);
    const PlantsTrialMesh *broken = plants_trial_mesh();
    StruckPlacement placement = { .ground = { shot->slope[0], shot->slope[1] } };
    camera_view_projection(camera, aspect, placement.view_proj);
    memcpy(placement.place, instance->place, sizeof placement.place);
    memcpy(placement.style, instance->style, sizeof placement.style);
    bool tree = plants_shape_is_tree(shape);
    StruckLook look = struck_look(shot, full, tree, instance->style[0], shape);
    placement.style[1] = plants_wound_mid(shape, full->max_y, instance->style[0]);
    placement.style[3] = look.mark[0];
    if (line) {
        bool dark = (shot->aim & PLANTS_TRIAL_AIM_DARK_LINE) != 0;
        /* Two pixels, as the block's outline. */
        placement.line[0] = 4.0f * pixel[0];
        placement.line[1] = 4.0f * pixel[1];
        placement.line[2] = 0.30f;
        placement.line[3] = 1.0f;
        look.line_colour[0] = dark ? 0.0f : 0.75f;
        look.line_colour[1] = dark ? 0.0f : 0.68f;
        look.line_colour[2] = dark ? 0.0f : 0.50f;
        look.line_colour[3] = 1.0f;
    }
    sg_apply_pipeline(renderer->struck_pipeline);
    sg_apply_uniforms(0, &SG_RANGE(placement));
    sg_apply_uniforms(PLANT_LIGHTING_BLOCK, &SG_RANGE(renderer->lighting));
    sg_apply_uniforms(PLANT_SKY_BLOCK, &(sg_range){ sky, sizeof *sky });
    sg_apply_uniforms(PLANT_CARRIED_BLOCK, &(sg_range){ seen, sizeof *seen });
    sg_apply_uniforms(PLANT_BEAM_BLOCK, &(sg_range){ beamed, sizeof *beamed });
    sg_apply_uniforms(STRUCK_LOOK_BLOCK, &SG_RANGE(look));
    sg_apply_bindings(&(sg_bindings){
        .vertex_buffers = { broken != nullptr ? renderer->broken_vertices : renderer->vertices },
        .views = { carried->grids_view, beams->boxes_view },
    });
    uint32_t first = broken != nullptr ? broken->first : whole->first;
    uint32_t count = broken != nullptr ? broken->count : whole->count;
    sg_draw((int)first, (int)count, line ? 8 : 1);
}
