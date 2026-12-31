#include "actors_render.h"

#include <stdckdint.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>

#include "gl_needs.h"
#include "gpu_errors.h"
#include "haze.h"
#include "world_target.h"

#define GLSL_TEXT(x) #x
#define GLSL_VALUE(x) GLSL_TEXT(x)

/* The actor shader reads a bone as three texels, a row-major 3x4 transform, one row per texel. */
static_assert(MORK_FLOATS_PER_BONE == 3 * 4, "the actor shader's texels per bone");
static_assert(SHADES_BINDING < GL_NEEDS_BINDINGS, "the shades binding fits gl_needs");

/* Content's sun, the frame's sky and its fog, which fades as the terrain's does (SKY_GLSL's
   `fade`). An actor is drawn by the light its body stands in (`MorkActorsView::lights`) and by the
   carried lights at each fragment's voxel (D-KVS3DS6QHWFJRKUP): its sky light as the terrain
   draws it (SKY_GLSL's `sky_lit`) in the sky light's hue, its block light in white and each carried
   light at its level in its colour, through the terrain's light curve, the picture taking the
   sources' brightest channel by channel as the terrain does (CARRIED_GLSL's `carried_tint`). So it
   is never below the sim at any voxel of its body: in a cave as dark as the cave, under the moon
   moonlit, beside a glowstick lit by it. A carried light is the brighter of the grid's voxel the
   fragment is in, one of the eight around it, and their blend; a light whose lit voxels are all
   farther than those eight is passed over unread. A beam lights the fragment's own point, reading its bone's
   visibility bit from the packed per-bone shade records (mork_core_actor_shades, BEAMS_GLSL_SHADE) when a
   valid record is held for that actor and beam, and falling back to the exact voxel walk (BEAMS_GLSL_LIGHT)
   otherwise, with no side to nudge it off. The sun's and the sky's shares shade that light
   by the surface's facing, as the terrain's faces and occlusion shade a face; where no light is,
   black, fogged or not, as unlit terrain is. Vertex colours are linear, the target is not; the
   hue, sRGB, is laid on the encoded colour, as terrain lays it, by `lit_hue`, whose light factor
   the light check reads (light_check.h). */
#define LIGHTING                                                                                                       \
    "uniform vec4 sun;\n"                                                                                             \
    "uniform vec4 fog;\n"                                                                                              \
    /* The sun's share of a face square to it, and the sky's of a face looking down and up. */                        \
    "uniform vec4 shares;\n"                                                                                           \
    /* The terrain's light curve (LightCurve), its own slot unused. */                                                \
    "uniform vec4 curve;\n"                                                                                            \
    /* The haze before the figure as a whole (haze.h). */                                                              \
    "#ifdef HAZE\n"                                                                                                   \
    "flat in vec4 v_haze;\n"                                                                                          \
    "#endif\n"                                                                                                        \
    "const float VOXEL_METRES = float(" GLSL_VALUE(MORK_CHUNK_EDGE_METRES) ") / float(" GLSL_VALUE(                   \
        MORK_CHUNK_EDGE_VOXELS) ");\n"                                                                                 \
    /* The level of light `i` at `p`, in voxels from its grid's lowest corner. The eight voxels lie in one to       \
       eight blocks, so each is read from its own. */                                                                 \
    "float carried_at_point(int i, vec3 p) {\n"                                                                        \
    "  vec3 q = p - 0.5;\n"                                                                                            \
    "  ivec3 b = ivec3(floor(q));\n"                                                                                   \
    "  vec3 f = q - vec3(b);\n"                                                                                        \
    "  ivec3 first = b + carried_at[i].xyz;\n"                                                                        \
    "  float c[8];\n"                                                                                                  \
    "  for (int k = 0; k < 8; k++) {\n"                                                                                \
    "    ivec3 v = first + ivec3(k & 1, k >> 2, (k >> 1) & 1);\n"                                                      \
    "    c[k] = carried_level(carried_block(i, (v >> 1) - (carried_at[i].xyz >> 1)), carried_shift(v));\n"             \
    "  }\n"                                                                                                            \
    "  float low = mix(mix(c[0], c[1], f.x), mix(c[2], c[3], f.x), f.z);\n"                                            \
    "  float high = mix(mix(c[4], c[5], f.x), mix(c[6], c[7], f.x), f.z);\n"                                           \
    "  ivec3 in_it = ivec3(floor(p)) - b;\n"                                                                          \
    "  return max(c[in_it.x + 4 * in_it.y + 2 * in_it.z], mix(low, high, f.y));\n"                                        \
    "}\n"                                                                                                              \
    /* The shade as `lit_surface` takes it: with the trial's shade on the world three channels, here all one. */       \
    "#if defined(SHADE) && !defined(SHADE_FIGURES)\n"                                                                  \
    "#define SHADED vec3(shade)\n"                                                                                     \
    "#else\n"                                                                                                          \
    "#define SHADED shade\n"                                                                                           \
    "#endif\n"                                                                                                         \
    /* `n` is the way the surface faces, or, with the trial's shade on figures, the shade the vertex stage made of it. */ \
    "vec3 lit(vec3 albedo, vec3 n, vec3 seen, float sky_light_level, float block_level) {\n"                           \
    "#ifndef SHADE_FIGURES\n"                                                                                          \
    "  float direct = max(dot(n, sun.xyz), 0.0);\n"                                                                    \
    "  float hemi = 0.5 + 0.5 * n.y;\n"                                                                                \
    "#endif\n"                                                                                                         \
    "  float sky_level = sky_lit(sky_light_level);\n"                                                                  \
    "  vec3 tint = vec3(0.0);\n"                                                                                       \
    "  float most = 0.0;\n"                                                                                            \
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
    "    if (i > 0 && carried_colour[i].rgb != carried_colour[i - 1].rgb) {\n"                                          \
    "      carried_tint(tint, most, curve, run, carried_colour[i - 1].rgb);\n"                                          \
    "      run = 0.0;\n"                                                                                                \
    "    }\n"                                                                                                          \
    /* The eight voxels read lie within three of the one the point is in along the axes, and the     \
       middle of that one within one and a half of the point. */                                     \
    "    vec3 off = abs(p - carried_reach[i].xyz);\n"                                                                  \
    "    if (off.x + off.y + off.z > carried_reach[i].w + 4.5) {\n"                                                    \
    "      continue;\n"                                                                                                \
    "    }\n"                                                                                                          \
    "    vec3 from = p - vec3(carried_at[i].xyz);\n"                                                                   \
    "    float carried = carried_at_point(i, from);\n"                                                                 \
    "    run = max(run, carried);\n"                                                                                   \
    "    level = max(level, carried);\n"                                                                               \
    "  }\n"                                                                                                            \
    "  carried_tint(tint, most, curve, run, carried_colour[max(carried_count.x - 1, 0)].rgb);\n"                     \
    "#ifndef SHADE_FIGURES\n"                                                                                          \
    "  float shade = shares.x * direct + mix(shares.y, shares.z, hemi);\n"                                             \
    "#else\n"                                                                                                          \
    "  vec3 shade = n;\n"                                                                                              \
    "#endif\n"                                                                                                         \
    "  vec3 hue = most > 0.0 ? tint / most : vec3(0.0);\n"                                                             \
    "  vec3 lit = lit_hue(lit_surface(albedo, brightness(curve, level), 1.0, SHADED), hue);\n"                         \
    "  lit = lit_checked(lit, seen, CHECK_ACTOR);\n"                                                                   \
    "#ifdef HAZE\n"                                                                                                   \
    "  return hazed(v_haze, lit, level);\n"                                                                           \
    "#else\n"                                                                                                         \
    "  return fade(curve, fog, lit, level, sky_light_level, length(seen));\n"                                         \
    "#endif\n"                                                                                                        \
    "}\n"

/* The fragment stage's uniform blocks: LIGHTING's from content, the frame's sky and its carried lights. */
constexpr int LIGHTING_BLOCK = 1;
constexpr int SKY_BLOCK = 2;
constexpr int CARRIED_BLOCK = 3;
constexpr int BEAM_BLOCK = 4;
/* And the vertex stage's, with the trial's shade on figures. */
constexpr int SHADE_BLOCK = 5;

/* One text for every pipeline: an actor drawn depth first is lit only where the depth of its first draw and of its
   second are the same to the last bit, which `invariant` holds two programs to whatever else each computes. */
static const char *const ACTOR_VS = "#version 430\n"
                                    "invariant gl_Position;\n"
                                    "uniform mat4 view_proj;\n"
                                    "uniform sampler2D palette;\n"
                                    "layout(location = 0) in vec3 position;\n"
                                    "layout(location = 1) in vec3 normal;\n"
                                    "layout(location = 2) in vec4 color;\n"
                                    "layout(location = 3) in uint bone;\n"
                                    /* The actor's feet relative to the camera, and its yaw. */
                                    "layout(location = 4) in vec4 placement;\n"
                                    /* The sky light and the block light its body stands in. */
                                    "layout(location = 5) in vec2 light;\n"
                                    /* The actor's row of the palette and of the flashlight-shade header table. */
                                    "layout(location = 6) in uint row;\n"
                                    "#ifdef SHADE_FIGURES\n" SHADE_OUT
                                    "#else\n"
                                    "out vec3 v_normal;\n"
                                    "#endif\n"
                                    "out vec3 v_color;\n"
                                    "out vec3 v_seen;\n"
                                    "flat out float v_sky;\n"
                                    "flat out float v_block;\n"
                                    "flat out uint v_row;\n"
                                    "flat out uint v_bone;\n"
                                    /* The haze is the figure's and not a pixel's, a horde being so many pixels: that
                                       before its middle, which stands so many metres over its feet. A uniform is of the
                                       whole program, whose blocks for the lit stage hold these. */
                                    "#ifdef HAZE\n"
                                    "flat out vec4 v_haze;\n"
                                    "uniform vec4 fog;\n"
                                    "uniform vec4 curve;\n"
                                    "const float MIDDLE = 0.9;\n"
                                    "#endif\n"
                                    "void main() {\n"
                                    "  ivec2 at = ivec2(int(bone) * 3, int(row));\n"
                                    "  vec4 r0 = texelFetch(palette, at, 0);\n"
                                    "  vec4 r1 = texelFetch(palette, at + ivec2(1, 0), 0);\n"
                                    "  vec4 r2 = texelFetch(palette, at + ivec2(2, 0), 0);\n"
                                    "  vec4 p = vec4(position, 1.0);\n"
                                    "  vec3 body = vec3(dot(r0, p), dot(r1, p), dot(r2, p));\n"
                                    "  vec3 n = vec3(dot(r0.xyz, normal), dot(r1.xyz, normal), dot(r2.xyz, normal));\n"
                                    "  float c = cos(placement.w), s = sin(placement.w);\n"
                                    "  mat3 yaw = mat3(c, 0.0, -s, 0.0, 1.0, 0.0, s, 0.0, c);\n"
                                    "  vec3 seen = yaw * body + placement.xyz;\n"
                                    "#ifdef SHADE_FIGURES\n"
                                    "  vec3 way = normalize(yaw * n);\n"
                                    "  v_shade = shade_between(shade_open(way), shade_shut(way), light.x);\n"
                                    "#ifdef SHADE_PROOF\n"
                                    "  v_turned = way;\n"
                                    "#endif\n"
                                    "#else\n"
                                    "  v_normal = yaw * n;\n"
                                    "#endif\n"
                                    "#ifdef HAZE\n"
                                    "  v_haze = haze_over(curve, fog, light.x, placement.xyz + vec3(0.0, MIDDLE, 0.0));\n"
                                    "#endif\n"
                                    "  v_color = color.rgb;\n"
                                    "  v_seen = seen;\n"
                                    "  v_sky = light.x;\n"
                                    "  v_block = light.y;\n"
                                    "  v_row = row;\n"
                                    "  v_bone = bone;\n"
                                    "  gl_Position = view_proj * vec4(seen, 1.0);\n"
                                    "}\n";

/* The fragment stage's source before CARRIED_GLSL, and after it (`carried_shader`). Non-check runs
   keep ACTOR_FS verbatim; check runs swap in ACTOR_FS_CHECK, sharing ACTOR_FS_BODY so both run one
   shade lookup while the check copy also writes the vertex's own row and bone to the part target. */
static const char *const ACTOR_FS_HEAD = "#version 430\n" SKY_GLSL;
#define ACTOR_FACING_IN "#ifdef SHADE_FIGURES\n" SHADE_IN "#else\nin vec3 v_normal;\n#endif\n"
#define ACTOR_FS_INPUTS                                                                                                \
    LIGHTING ACTOR_FACING_IN "in vec3 v_color;\n"                                                                      \
             "in vec3 v_seen;\n"                                                                                       \
             "flat in float v_sky;\n"                                                                                  \
             "flat in float v_block;\n"                                                                                \
             "flat in uint v_row;\n"                                                                                   \
             "flat in uint v_bone;\n"                                                                                  \
             "layout(location = 0) out vec4 frag;\n"
#define ACTOR_FS_BODY                                                                                                  \
    "  if (beam_count.x > 0) {\n"                                                                                      \
    "    beam_shade_begin(v_row, v_bone);\n"                                                                           \
    "  }\n"                                                                                                            \
    "#ifdef SHADE_PROOF\n"                                                                                             \
    "#ifdef SHADE_FIGURES\n"                                                                                           \
    "  proof_way = v_turned;\n"                                                                                        \
    "#else\n"                                                                                                          \
    "  proof_way = normalize(v_normal);\n"                                                                             \
    "#endif\n"                                                                                                         \
    "  proof_raw = v_sky;\n"                                                                                           \
    "#endif\n"                                                                                                         \
    "#ifdef SHADE_FIGURES\n"                                                                                           \
    "  frag = vec4(lit(v_color, v_shade, v_seen, v_sky, v_block), 1.0);\n"                                             \
    "#else\n"                                                                                                          \
    "  frag = vec4(lit(v_color, normalize(v_normal), v_seen, v_sky, v_block), 1.0);\n"                                 \
    "#endif\n"
static const char *const ACTOR_FS = ACTOR_FS_INPUTS "void main() {\n" ACTOR_FS_BODY "}\n";
static const char *const ACTOR_FS_CHECK = ACTOR_FS_INPUTS "void main() {\n" ACTOR_FS_BODY
                                                          "#ifndef SHADE_PROOF\n"
                                                          "  check_part.xy = vec2(float(v_row), float(v_bone));\n"
                                                          "#endif\n"
                                                          "}\n";

/* The stage that lays an actor's depth, which the pipeline writes without it. */
static const char *const ACTOR_FS_DEPTH = "#version 430\nvoid main() {}\n";

/* A check run's marks, laid before the depth and written over by the light: an actor in no light at all, so that a
   pixel whose depth was laid and that the light then missed is judged darker than the sim (light_check.h). */
static const char *const ACTOR_FS_MARK = "in vec3 v_seen;\n"
                                         "flat in uint v_row;\n"
                                         "flat in uint v_bone;\n"
                                         "void main() {\n"
                                         "  check_light = vec4(0.0, v_seen);\n"
                                         "  check_part = vec4(float(v_row), float(v_bone), CHECK_ACTOR, 0.0);\n"
                                         "}\n";

typedef struct ActorUniforms {
    float view_proj[16];
} ActorUniforms;

/* Room for the fragment stage's source, joined as the pipeline is made (`carried_shader`). */
constexpr size_t ACTOR_FS_CAPACITY = 24576;

/* The shader of `vertex`, which is ACTOR_VS, and `fragment`, with what the vertex stage takes; `lit`, the look the lit
   stages have, adds what LIGHTING's and that look take, or is null for a stage that is not lit. */
static sg_shader make_actor_shader(const char *vertex, const char *fragment, const DaylightLook *lit, const char *label)
{
    sg_shader_desc desc = {
        .vertex_func.source = vertex,
        .fragment_func.source = fragment,
        .attrs = {
            [0] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "position" },
            [1] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "normal" },
            [2] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "color" },
            [3] = { .base_type = SG_SHADERATTRBASETYPE_UINT, .glsl_name = "bone" },
            [4] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "placement" },
            [5] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "light" },
            [6] = { .base_type = SG_SHADERATTRBASETYPE_UINT, .glsl_name = "row" },
        },
        .uniform_blocks[0] = {
            .stage = SG_SHADERSTAGE_VERTEX,
            .size = sizeof(ActorUniforms),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_MAT4, .glsl_name = "view_proj" },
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
        .label = label,
    };
    if (lit == nullptr) {
        return sg_make_shader(&desc);
    }
    desc.uniform_blocks[LIGHTING_BLOCK] = (sg_shader_uniform_block){
        .stage = SG_SHADERSTAGE_FRAGMENT,
        .size = sizeof(ActorLighting),
        .glsl_uniforms = {
            [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "sun" },
            [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "fog" },
            [2] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "shares" },
            [3] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "curve" },
        },
    };
    desc.uniform_blocks[SKY_BLOCK] = sky_block(lit->haze);
    desc.uniform_blocks[CARRIED_BLOCK] = (sg_shader_uniform_block){
        .stage = SG_SHADERSTAGE_FRAGMENT,
        .size = sizeof(CarriedUniforms),
        .glsl_uniforms = { CARRIED_UNIFORMS(0) },
    };
    desc.uniform_blocks[BEAM_BLOCK] = (sg_shader_uniform_block){
        .stage = SG_SHADERSTAGE_FRAGMENT,
        .size = sizeof(BeamUniforms),
        .glsl_uniforms = { BEAM_UNIFORMS },
    };
    if (lit->figures) {
        desc.uniform_blocks[SHADE_BLOCK] = (sg_shader_uniform_block){
            .stage = SG_SHADERSTAGE_VERTEX,
            .size = sizeof(ShadeUniforms),
            .glsl_uniforms = { SHADE_UNIFORMS },
        };
    }
    desc.views[1] = (sg_shader_view){
        .storage_buffer = {
            .stage = SG_SHADERSTAGE_FRAGMENT, .readonly = true, .glsl_binding_n = CARRIED_BINDING,
        },
    };
    desc.views[2] = (sg_shader_view){
        .storage_buffer = {
            .stage = SG_SHADERSTAGE_FRAGMENT, .readonly = true, .glsl_binding_n = BEAMS_BINDING,
        },
    };
    desc.views[3] = (sg_shader_view){
        .storage_buffer = {
            .stage = SG_SHADERSTAGE_FRAGMENT, .readonly = true, .glsl_binding_n = SHADES_BINDING,
        },
    };
    return sg_make_shader(&desc);
}

/* What every actor pipeline shares: the layout of ACTOR_VS and the targets of the world's pass. As it is, it draws an
   actor at once. */
static sg_pipeline_desc actor_pipeline_desc(sg_shader shader, LightCheckShading check, const char *label)
{
    sg_pipeline_desc desc = {
        .shader = shader,
        .layout = {
            .buffers = {
                [0] = { .stride = sizeof(MorkActorVertex) },
                [1] = { .stride = sizeof(MorkPlacement), .step_func = SG_VERTEXSTEP_PER_INSTANCE },
                [2] = { .stride = sizeof(ActorInstance), .step_func = SG_VERTEXSTEP_PER_INSTANCE },
            },
            .attrs = {
                [0] = { .buffer_index = 0, .offset = offsetof(MorkActorVertex, position), .format = SG_VERTEXFORMAT_FLOAT3 },
                [1] = { .buffer_index = 0, .offset = offsetof(MorkActorVertex, normal), .format = SG_VERTEXFORMAT_FLOAT3 },
                [2] = { .buffer_index = 0, .offset = offsetof(MorkActorVertex, color), .format = SG_VERTEXFORMAT_FLOAT4 },
                [3] = { .buffer_index = 0, .offset = offsetof(MorkActorVertex, bone), .format = SG_VERTEXFORMAT_UINT },
                [4] = { .buffer_index = 1, .offset = 0, .format = SG_VERTEXFORMAT_FLOAT4 },
                [5] = { .buffer_index = 2, .offset = offsetof(ActorInstance, sky), .format = SG_VERTEXFORMAT_FLOAT2 },
                [6] = { .buffer_index = 2, .offset = offsetof(ActorInstance, row), .format = SG_VERTEXFORMAT_UINT },
            },
        },
        .index_type = SG_INDEXTYPE_UINT32,
        .color_count = check.on ? 3 : 1,
        .colors[0].pixel_format = WORLD_COLOUR_FORMAT,
        .depth = { .pixel_format = WORLD_DEPTH_FORMAT, .compare = SG_COMPAREFUNC_LESS_EQUAL, .write_enabled = true },
        .sample_count = 1,
        .cull_mode = SG_CULLMODE_BACK,
        .face_winding = SG_FACEWINDING_CCW,
        .label = label,
    };
    if (check.on) {
        desc.colors[1].pixel_format = LIGHT_CHECK_FORMAT;
        desc.colors[2].pixel_format = LIGHT_CHECK_PART_FORMAT;
    }
    return desc;
}

/* Every pipeline that draws actors, with its shader; the marks' only in a check run. False when a stage's source does
   not fit, which its joining says on stderr; what the GPU refused shows in the pipelines' states. */
static bool make_actor_pipelines(ActorsRenderer *renderer, LightCheckShading check)
{
    static char head[ACTOR_FS_CAPACITY];
    static char fragment[ACTOR_FS_CAPACITY];
    static char after[ACTOR_FS_CAPACITY];
    const char *checked = light_check_head(head, sizeof head, ACTOR_FS_HEAD, check);
    const char *beamed = beams_shader(after, sizeof after, true, check.on ? ACTOR_FS_CHECK : ACTOR_FS);
    const char *source =
        checked == nullptr || beamed == nullptr ? nullptr : carried_shader(fragment, sizeof fragment, checked, beamed);
    /* The other programs lay depth and marks, and shade nothing. */
    static char shaded[ACTOR_FS_CAPACITY];
    bool apart = check.look.shade || check.look.haze;
    const char *vertex = apart ? daylight_vertex(shaded, sizeof shaded, &check.look, ACTOR_VS) : ACTOR_VS;
    if (source == nullptr || vertex == nullptr) {
        return false;
    }
    renderer->lit_shader = make_actor_shader(vertex, source, &check.look, "actor shader");
    sg_pipeline_desc at_once = actor_pipeline_desc(renderer->lit_shader, check, "actor pipeline");
    renderer->at_once = sg_make_pipeline(&at_once);
    sg_pipeline_desc seen = actor_pipeline_desc(renderer->lit_shader, check, "seen actor pipeline");
    seen.depth.compare = SG_COMPAREFUNC_EQUAL;
    seen.depth.write_enabled = false;
    renderer->seen = sg_make_pipeline(&seen);
    renderer->depth_shader = make_actor_shader(ACTOR_VS, ACTOR_FS_DEPTH, nullptr, "actor depth shader");
    sg_pipeline_desc depth = actor_pipeline_desc(renderer->depth_shader, check, "actor depth pipeline");
    for (int i = 0; i < depth.color_count; i++) {
        depth.colors[i].write_mask = SG_COLORMASK_NONE;
    }
    renderer->depth = sg_make_pipeline(&depth);
    if (!check.on) {
        return true;
    }
    int length = snprintf(fragment, sizeof fragment, "%s%s", checked, ACTOR_FS_MARK);
    if (length < 0 || (size_t)length >= sizeof fragment) {
        fprintf(stderr, "actors: the check's marks do not fit their stage\n");
        return false;
    }
    renderer->marked_shader = make_actor_shader(ACTOR_VS, fragment, nullptr, "actor mark shader");
    sg_pipeline_desc marked = actor_pipeline_desc(renderer->marked_shader, check, "actor mark pipeline");
    marked.colors[0].write_mask = SG_COLORMASK_NONE;
    marked.depth.write_enabled = false;
    renderer->marked = sg_make_pipeline(&marked);
    return true;
}

bool actors_render_kinds(MorkCore *core, uint32_t *kinds, uint32_t bones[static MORK_MAX_ACTOR_KINDS])
{
    if (mork_core_actor_kinds(core, kinds) != MorkResult_Ok || *kinds > MORK_MAX_ACTOR_KINDS) {
        fprintf(stderr, "actors: the core holds no actor kinds the renderer can draw\n");
        return false;
    }
    for (uint32_t kind = 0; kind < *kinds; kind++) {
        MorkActorMesh mesh = {};
        if (mork_core_actor_mesh(core, kind, 0, &mesh) != MorkResult_Ok) {
            fprintf(stderr, "actors: the core gave an error for kind %u's bones\n", (unsigned)kind);
            return false;
        }
        bones[kind] = mesh.bones;
    }
    return true;
}

/* Gives back the pipelines, their shaders and the sampler; nothing of one never made. */
static void let_go_lasting(ActorsRenderer *renderer)
{
    sg_pipeline *const pipelines[] = { &renderer->at_once, &renderer->marked, &renderer->depth, &renderer->seen };
    for (size_t i = 0; i < sizeof pipelines / sizeof *pipelines; i++) {
        sg_destroy_pipeline(*pipelines[i]);
        *pipelines[i] = (sg_pipeline){};
    }
    sg_shader *const shaders[] = { &renderer->lit_shader, &renderer->depth_shader, &renderer->marked_shader };
    for (size_t i = 0; i < sizeof shaders / sizeof *shaders; i++) {
        sg_destroy_shader(*shaders[i]);
        *shaders[i] = (sg_shader){};
    }
    sg_destroy_sampler(renderer->nearest);
    renderer->nearest = (sg_sampler){};
}

static bool pipeline_made(sg_pipeline pipeline)
{
    return sg_query_pipeline_state(pipeline) == SG_RESOURCESTATE_VALID;
}

/* The pipelines and the sampler, which no content or slot count changes, unless they are made already; none is
   kept when the GPU refuses one. */
static bool make_lasting(ActorsRenderer *renderer, LightCheckShading check)
{
    if (renderer->nearest.id != 0) {
        return true;
    }
    bool made = make_actor_pipelines(renderer, check) && pipeline_made(renderer->at_once)
        && pipeline_made(renderer->depth) && pipeline_made(renderer->seen)
        && (!check.on || pipeline_made(renderer->marked));
    renderer->nearest = sg_make_sampler(&(sg_sampler_desc){
        .min_filter = SG_FILTER_NEAREST,
        .mag_filter = SG_FILTER_NEAREST,
        .wrap_u = SG_WRAP_CLAMP_TO_EDGE,
        .wrap_v = SG_WRAP_CLAMP_TO_EDGE,
    });
    made = sg_query_sampler_state(renderer->nearest) == SG_RESOURCESTATE_VALID && made;
    /* Under GL, sokol's state does not tell what the driver refused (terrain.c). */
    if (gpu_errors_failed(gpu_next_error) || !made) {
        fprintf(stderr, "actors: the GPU refused a pipeline or the sampler\n");
        let_go_lasting(renderer);
        return false;
    }
    return true;
}

/* Every kind's mesh at every level on the GPU, and its spheres in the arrays held. */
static bool make_meshes(ActorsRenderer *renderer, MorkCore *core)
{
    for (uint32_t kind = 0; kind < renderer->kind_count; kind++) {
        const MorkActorVertex *meshes[MORK_MAX_ACTOR_LEVELS];
        for (uint32_t level = 0; level < renderer->level_count; level++) {
            MorkActorMesh mesh = {};
            if (mork_core_actor_mesh(core, kind, level, &mesh) != MorkResult_Ok) {
                fprintf(stderr, "actors: the core gave an error for kind %u's mesh at level %u\n", (unsigned)kind,
                        (unsigned)level);
                return false;
            }
            size_t vertex_bytes, index_bytes;
            if (ckd_mul(&vertex_bytes, mesh.vertex_count, sizeof *mesh.vertices)
                || ckd_mul(&index_bytes, mesh.index_count, sizeof *mesh.indices) || mesh.index_count > INT32_MAX) {
                fprintf(stderr, "actors: kind %u's mesh at level %u is too large to draw\n", (unsigned)kind,
                        (unsigned)level);
                return false;
            }
            renderer->vertices[kind][level] = sg_make_buffer(&(sg_buffer_desc){
                .data = { mesh.vertices, vertex_bytes },
                .label = "actor mesh vertices",
            });
            renderer->indices[kind][level] = sg_make_buffer(&(sg_buffer_desc){
                .usage.index_buffer = true,
                .data = { mesh.indices, index_bytes },
                .label = "actor mesh indices",
            });
            if (sg_query_buffer_state(renderer->vertices[kind][level]) != SG_RESOURCESTATE_VALID
                || sg_query_buffer_state(renderer->indices[kind][level]) != SG_RESOURCESTATE_VALID) {
                fprintf(stderr, "actors: the GPU refused kind %u's mesh at level %u\n", (unsigned)kind,
                        (unsigned)level);
                return false;
            }
            renderer->vertex_counts[kind][level] = mesh.vertex_count;
            renderer->index_counts[kind][level] = mesh.index_count;
            renderer->bones[kind] = mesh.bones;
            renderer->depth_first[kind][level] = mesh.depth_first != 0;
            meshes[level] = mesh.vertices;
        }
        actors_cull_bone_spheres(meshes, renderer->vertex_counts[kind], renderer->level_count, renderer->bones[kind],
                                 renderer->store.spheres[kind]);
    }
    return true;
}

/* The palette, one image with a row for each slot of the table, and the buffers of the actors the view may see. */
static bool make_slots(ActorsRenderer *renderer)
{
    renderer->palette = sg_make_image(&(sg_image_desc){
        .usage.write_transient = true,
        .width = (int)(renderer->row_floats / 4),
        .height = (int)renderer->capacity,
        .pixel_format = SG_PIXELFORMAT_RGBA32F,
        .label = "actor palette",
    });
    if (sg_query_image_state(renderer->palette) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "actors: the GPU refused the palette\n");
        return false;
    }
    renderer->palette_view = sg_make_view(&(sg_view_desc){ .texture.image = renderer->palette });
    if (sg_query_view_state(renderer->palette_view) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "actors: the GPU refused the palette's view\n");
        return false;
    }
    renderer->placements = sg_make_buffer(&(sg_buffer_desc){
        .usage.write_transient = true,
        .size = (size_t)renderer->capacity * sizeof(MorkPlacement),
        .label = "actor placements",
    });
    if (sg_query_buffer_state(renderer->placements) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "actors: the GPU refused the placements buffer\n");
        return false;
    }
    renderer->instances = sg_make_buffer(&(sg_buffer_desc){
        .usage.write_transient = true,
        .size = (size_t)renderer->capacity * sizeof(ActorInstance),
        .label = "actor instances",
    });
    if (sg_query_buffer_state(renderer->instances) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "actors: the GPU refused the instances buffer\n");
        return false;
    }
    size_t shades_bytes = (size_t)renderer->store.shade_capacity * sizeof(uint32_t);
    renderer->shades = sg_make_buffer(&(sg_buffer_desc){
        .usage = { .storage_buffer = true, .write_transient = true },
        .size = shades_bytes != 0 ? shades_bytes : sizeof(uint32_t),
        .label = "actor shades",
    });
    if (sg_query_buffer_state(renderer->shades) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "actors: the GPU refused the shades buffer\n");
        return false;
    }
    renderer->shades_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = renderer->shades });
    if (sg_query_view_state(renderer->shades_view) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "actors: the GPU refused the shades view\n");
        return false;
    }
    return true;
}

/* What actors_render_hold makes from the content and the slots, but for giving back what it made when it fails. */
static bool make_session(ActorsRenderer *renderer, MorkCore *core, uint32_t slots)
{
    const MorkContent *content = mork_core_content(core);
    if (content == nullptr) {
        fprintf(stderr, "actors: the core holds no content\n");
        return false;
    }
    int tallest = sg_query_limits().max_image_size_2d;
    if (tallest <= 0 || slots > (uint32_t)tallest) {
        fprintf(stderr, "actors: the table holds %u slots, more than the %d rows of the largest image this GPU makes\n",
                (unsigned)slots, tallest);
        return false;
    }
    uint32_t kinds = 0;
    uint32_t bones[MORK_MAX_ACTOR_KINDS];
    if (!actors_render_kinds(core, &kinds, bones)) {
        return false;
    }
    uint32_t levels = 0;
    if (mork_core_actor_levels(core, &levels) != MorkResult_Ok || levels == 0 || levels > MORK_MAX_ACTOR_LEVELS) {
        fprintf(stderr, "actors: the core holds no levels of actor meshes the renderer can draw\n");
        return false;
    }
    if (!actors_store_make(&renderer->store, slots, kinds, bones)) {
        fprintf(stderr, "actors: no memory for %u actors\n", (unsigned)slots);
        return false;
    }
    renderer->content_load = content->load;
    renderer->capacity = slots;
    renderer->kind_count = kinds;
    renderer->level_count = levels;
    /* A row holds every bone of the kind that has the most, as the table's rows do, which the first view of a session
       is held to. */
    for (uint32_t kind = 0; kind < kinds; kind++) {
        uint32_t floats = bones[kind] * MORK_FLOATS_PER_BONE;
        renderer->row_floats = floats > renderer->row_floats ? floats : renderer->row_floats;
    }
    if (!make_meshes(renderer, core) || !make_slots(renderer)) {
        return false;
    }
    /* Under GL, sokol calls a buffer or an image valid whatever the driver did with its storage. */
    if (gpu_errors_failed(gpu_next_error)) {
        fprintf(stderr, "actors: the GPU ran out of memory for %u actors\n", (unsigned)slots);
        return false;
    }
    return true;
}

bool actors_render_made_for(const ActorsRenderer *renderer, const MorkCore *core, uint32_t slots)
{
    const MorkContent *content = mork_core_content(core);
    return renderer->store.block != nullptr && renderer->capacity == slots && content != nullptr
        && renderer->content_load == content->load;
}

bool actors_render_hold(ActorsRenderer *renderer, MorkCore *core, uint32_t slots, const MorkViewSettings *view,
                        LightCheckShading check)
{
    const float *sun = view->sun_direction;
    renderer->lighting = (ActorLighting){
        .sun = { sun[0], sun[1], sun[2], 0.0f },
        .shares = { view->actor_sun_share, view->actor_sky_below_share, view->actor_sky_above_share },
        .curve = light_curve(view, 0.0f),
    };
    if (!gpu_errors_clear(gpu_next_error)) {
        fprintf(stderr, "actors: the GPU context is lost or stays in error\n");
    } else if (make_lasting(renderer, check) && make_session(renderer, core, slots)) {
        return true;
    }
    actors_render_let_go(renderer);
    return false;
}

void actors_render_let_go(ActorsRenderer *renderer)
{
    /* Releasing a handle never made does nothing. */
    for (uint32_t kind = 0; kind < MORK_MAX_ACTOR_KINDS; kind++) {
        for (uint32_t level = 0; level < MORK_MAX_ACTOR_LEVELS; level++) {
            sg_destroy_buffer(renderer->vertices[kind][level]);
            sg_destroy_buffer(renderer->indices[kind][level]);
        }
    }
    sg_destroy_view(renderer->palette_view);
    sg_destroy_image(renderer->palette);
    sg_destroy_buffer(renderer->placements);
    sg_destroy_buffer(renderer->instances);
    sg_destroy_view(renderer->shades_view);
    sg_destroy_buffer(renderer->shades);
    actors_store_free(&renderer->store);
    ActorsRenderer kept = {
        .lit_shader = renderer->lit_shader,
        .depth_shader = renderer->depth_shader,
        .marked_shader = renderer->marked_shader,
        .at_once = renderer->at_once,
        .marked = renderer->marked,
        .depth = renderer->depth,
        .seen = renderer->seen,
        .lighting = renderer->lighting,
        .nearest = renderer->nearest,
    };
    *renderer = kept;
}

void actors_render_shutdown(ActorsRenderer *renderer)
{
    actors_render_let_go(renderer);
    let_go_lasting(renderer);
    *renderer = (ActorsRenderer){};
}

void actors_render_upload(ActorsRenderer *renderer, const MorkActorsView *view)
{
    renderer->rows = view->rows;
    /* The view's ranges are indexed by kind and level, as the renderer's levels are the core's. */
    for (uint32_t kind = 0; kind < renderer->kind_count; kind++) {
        for (uint32_t level = 0; level < renderer->level_count; level++) {
            bool given = kind < view->kind_count && level < view->level_count;
            renderer->drawn[kind][level] = given ? view->ranges[kind * view->level_count + level] : (MorkKindRange){};
        }
    }
    if (view->rows == 0) {
        return;
    }
    sg_write_image_transient(&(sg_write_image_desc){
        .src.data = { view->palette, (size_t)view->rows * view->row_floats * sizeof(float) },
        .dst.image = renderer->palette,
        .size = { .width = (int)(view->row_floats / 4), .height = (int)view->rows, .num_slices = 1 },
    });
    /* The table the view comes from was made for the renderer's capacity, so its rows fit. The two
       levels go up as floats: sokol has no vertex format of two unsigned bytes, and a few bytes a row
       for the few hundred actors in view cost nothing worth a packed format. */
    for (uint32_t kind = 0; kind < renderer->kind_count; kind++) {
        for (uint32_t level = 0; level < renderer->level_count; level++) {
            const MorkKindRange *range = &renderer->drawn[kind][level];
            for (uint32_t row = range->first_row; row < range->first_row + range->rows; row++) {
                renderer->store.row_placements[row] = view->placements[row];
                renderer->store.row_instances[row] = (ActorInstance){
                    .sky = (float)view->lights[row].sky,
                    .block = (float)view->lights[row].block,
                    .row = row,
                };
                renderer->store.boxes[row] =
                    actors_cull_box(renderer->store.spheres[kind], renderer->bones[kind],
                                    &view->palette[(size_t)row * view->row_floats], &view->placements[row]);
            }
        }
    }
}

bool actors_render_cull(ActorsRenderer *renderer, MorkCore *core, const Camera *camera, float aspect,
                        uint64_t beams_live)
{
    Frustum frustum;
    camera_frustum(camera, aspect, &frustum);
    uint32_t at = 0;
    for (uint32_t kind = 0; kind < renderer->kind_count; kind++) {
        for (uint32_t level = 0; level < renderer->level_count; level++) {
            const MorkKindRange *range = &renderer->drawn[kind][level];
            uint32_t seen = actors_cull_compact(&frustum, renderer->store.boxes, renderer->store.row_placements,
                                                renderer->store.row_instances, range->first_row, range->rows,
                                                renderer->store.seen_placements, renderer->store.seen_instances, at);
            renderer->submitted[kind][level] = (MorkKindRange){ .first_row = at, .rows = seen };
            at += seen;
        }
    }
    memset(renderer->store.row_submitted, 0, (size_t)renderer->capacity * sizeof *renderer->store.row_submitted);
    for (uint32_t kind = 0; kind < renderer->kind_count; kind++) {
        for (uint32_t level = 0; level < renderer->level_count; level++) {
            actors_cull_mark_submitted(renderer->store.row_submitted, renderer->store.seen_instances,
                                       renderer->submitted[kind][level]);
        }
    }
    float view_projection[16];
    camera_view_projection(camera, aspect, view_projection);
    renderer->left_out = 0;
    for (uint32_t kind = 0; kind < renderer->kind_count; kind++) {
        for (uint32_t level = 0; level < renderer->level_count; level++) {
            const MorkKindRange *range = &renderer->drawn[kind][level];
            renderer->left_out += actors_cull_left_out(view_projection, renderer->store.row_placements,
                                                       renderer->store.row_submitted, range->first_row, range->rows);
        }
    }
    renderer->walked = 0;
    if (at == 0) {
        return true;
    }
    if (beams_live != 0 && renderer->rows > 0) {
        uint32_t used = 0;
        uint32_t walked = 0;
        MorkResult packed = mork_core_actor_shades(core, &camera->eye, renderer->store.boxes,
                                                   renderer->store.row_submitted, renderer->rows,
                                                   renderer->store.shade_words, renderer->store.shade_capacity,
                                                   &used, &walked);
        if (packed != MorkResult_Ok) {
            fprintf(stderr, "actors: the core gave an error for the flashlight shades (result %u)\n", (unsigned)packed);
            return false;
        }
        renderer->walked = walked;
        if (used == 0) {
            /* Frozen beams while disconnected or ending hold no core shade state: zero headers so
               every fragment falls back to exact voxel walks rather than reading stale GPU words. */
            used = renderer->rows * 2u;
            memset(renderer->store.shade_words, 0, (size_t)used * sizeof(uint32_t));
        }
        sg_write_buffer_transient(&(sg_write_buffer_desc){
            .src.data = { renderer->store.shade_words, (size_t)used * sizeof(uint32_t) },
            .dst.buffer = renderer->shades,
        });
    }
    sg_write_buffer_transient(&(sg_write_buffer_desc){
        .src.data = { renderer->store.seen_placements, (size_t)at * sizeof *renderer->store.seen_placements },
        .dst.buffer = renderer->placements,
    });
    sg_write_buffer_transient(&(sg_write_buffer_desc){
        .src.data = { renderer->store.seen_instances, (size_t)at * sizeof *renderer->store.seen_instances },
        .dst.buffer = renderer->instances,
    });
    return true;
}

/* Whether the last cull left any actor that is drawn depth first, or for false, any drawn at once. */
static bool any_submitted(const ActorsRenderer *renderer, bool depth_first)
{
    for (uint32_t kind = 0; kind < renderer->kind_count; kind++) {
        for (uint32_t level = 0; level < renderer->level_count; level++) {
            if (renderer->submitted[kind][level].rows != 0 && renderer->depth_first[kind][level] == depth_first) {
                return true;
            }
        }
    }
    return false;
}

/* The submitted actors that are drawn depth first, or those that are not, one instanced draw per kind and level, by
   the pipeline and the uniforms applied. `views` are those the pipeline's stages take. */
static void draw_submitted(const ActorsRenderer *renderer, bool depth_first, const sg_bindings *views)
{
    for (uint32_t kind = 0; kind < renderer->kind_count; kind++) {
        for (uint32_t level = 0; level < renderer->level_count; level++) {
            const MorkKindRange *range = &renderer->submitted[kind][level];
            if (range->rows == 0 || renderer->depth_first[kind][level] != depth_first) {
                continue;
            }
            /* No base instance below GL 4.2: the placements and the instances start at the range's first
               by offset. */
            sg_bindings bindings = *views;
            bindings.vertex_buffers[0] = renderer->vertices[kind][level];
            bindings.vertex_buffers[1] = renderer->placements;
            bindings.vertex_buffers[2] = renderer->instances;
            bindings.vertex_buffer_offsets[1] = (int)(range->first_row * sizeof(MorkPlacement));
            bindings.vertex_buffer_offsets[2] = (int)(range->first_row * sizeof(ActorInstance));
            bindings.index_buffer = renderer->indices[kind][level];
            sg_apply_bindings(&bindings);
            sg_draw(0, (int)renderer->index_counts[kind][level], (int)range->rows);
        }
    }
}

void actors_render_draw(const ActorsRenderer *renderer, const Camera *camera, float aspect, const SkyUniforms *sky,
                        const CarriedLights *carried, const CarriedUniforms *seen, const BeamLights *beams,
                        const BeamUniforms *beamed, const ShadeUniforms *shade)
{
    ActorUniforms uniforms = {};
    camera_view_projection(camera, aspect, uniforms.view_proj);
    const sg_bindings placed = {
        .views[0] = renderer->palette_view,
        .samplers[0] = renderer->nearest,
    };
    sg_bindings lit = placed;
    lit.views[1] = carried->grids_view;
    lit.views[2] = beams->boxes_view;
    lit.views[3] = renderer->shades_view;
    const sg_range sky_shown = sky_range(sky);
    /* Those drawn at once go first, so that they hide what stands behind them from the light of the others too. */
    for (int depth_first = 0; depth_first < 2; depth_first++) {
        if (!any_submitted(renderer, depth_first != 0)) {
            continue;
        }
        if (depth_first != 0) {
            const sg_pipeline before[] = { renderer->marked, renderer->depth };
            for (size_t i = 0; i < sizeof before / sizeof *before; i++) {
                /* The marks are a check run's alone. */
                if (before[i].id != 0) {
                    sg_apply_pipeline(before[i]);
                    sg_apply_uniforms(0, &SG_RANGE(uniforms));
                    draw_submitted(renderer, true, &placed);
                }
            }
        }
        sg_apply_pipeline(depth_first != 0 ? renderer->seen : renderer->at_once);
        sg_apply_uniforms(0, &SG_RANGE(uniforms));
        sg_apply_uniforms(LIGHTING_BLOCK, &SG_RANGE(renderer->lighting));
        sg_apply_uniforms(SKY_BLOCK, &sky_shown);
        sg_apply_uniforms(CARRIED_BLOCK, &(sg_range){ seen, sizeof *seen });
        sg_apply_uniforms(BEAM_BLOCK, &(sg_range){ beamed, sizeof *beamed });
        if (shade != nullptr) {
            sg_apply_uniforms(SHADE_BLOCK, &(sg_range){ shade, sizeof *shade });
        }
        draw_submitted(renderer, depth_first != 0, &lit);
    }
}

ActorsLoad actors_render_load(const ActorsRenderer *renderer)
{
    ActorsLoad load = { .walked = renderer->walked, .left_out = renderer->left_out };
    for (uint32_t kind = 0; kind < renderer->kind_count; kind++) {
        for (uint32_t level = 0; level < renderer->level_count; level++) {
            uint64_t rows = renderer->drawn[kind][level].rows;
            load.actors += rows;
            load.by_kind[kind] += rows;
            load.by_level[level] += rows;
            load.bones += rows * renderer->bones[kind];
            uint64_t submitted = renderer->submitted[kind][level].rows;
            load.submitted += submitted;
            load.submitted_by_level[level] += submitted;
            load.vertices += submitted * renderer->vertex_counts[kind][level];
            /* Three indices a triangle. */
            load.triangles += submitted * (renderer->index_counts[kind][level] / 3);
            if (submitted != 0) {
                load.draws += renderer->depth_first[kind][level] ? 2 : 1;
            }
        }
    }
    return load;
}
