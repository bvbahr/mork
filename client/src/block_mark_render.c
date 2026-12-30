#include "block_mark_render.h"

#include <stdio.h>

#include "world_target.h"

/* Two triangles for each of a box's six sides, made from the vertex index alone. */
constexpr int BOX_VERTICES = 36;

static const char *const MARK_VS =
    "#version 410\n"
    "uniform mat4 view_proj;\n"
    "uniform vec4 corner;\n"
    "uniform vec4 size;\n"
    "uniform vec4 lean;\n"
    "const vec2 CORNERS[6] = vec2[6](vec2(0, 0), vec2(1, 0), vec2(1, 1), vec2(0, 0), vec2(1, 1), vec2(0, 1));\n"
    /* Where on its side a point is, from 0 to 1 each way. */
    "out vec2 v_at;\n"
    "flat out vec3 v_side;\n"
    "void main() {\n"
    "  int side = gl_VertexID / 6;\n"
    "  int axis = side / 2;\n"
    "  bool high = side % 2 == 1;\n"
    "  v_at = CORNERS[gl_VertexID % 6];\n"
    /* The low side is wound the other way, so that both face out. */
    "  vec2 across = high ? v_at : v_at.yx;\n"
    "  vec3 place;\n"
    "  place[axis] = high ? 1.0 : 0.0;\n"
    "  place[(axis + 1) % 3] = across.x;\n"
    "  place[(axis + 2) % 3] = across.y;\n"
    "  v_side = vec3(0.0);\n"
    "  v_side[axis] = high ? 1.0 : -1.0;\n"
    /* Every corner for the one across from it, with the eye within. */
    "  if (corner.w < 0.0) place = 1.0 - place;\n"
    "  vec3 edges = vec3(size.x, size.y + dot(place.xz, lean.xy), size.z);\n"
    "  gl_Position = view_proj * vec4(corner.xyz + place * edges, 1.0);\n"
    "}\n";

/* The outline is as many pixels wide however near the block is and however slanted the side, which a
   line of the world's own size is not: at the end of a player's reach it would break up on the ground.
   Drawn as a band inside each side, as OpenGL need draw no line wider than a pixel. */
static const char *const MARK_FS =
    "#version 410\n"
    "uniform vec4 outline;\n"
    "uniform vec4 tint;\n"
    "uniform vec4 side;\n"
    "in vec2 v_at;\n"
    "flat in vec3 v_side;\n"
    "out vec4 frag;\n"
    "void main() {\n"
    "  vec2 pixel = vec2(length(vec2(dFdx(v_at.x), dFdy(v_at.x))), length(vec2(dFdx(v_at.y), dFdy(v_at.y))));\n"
    "  vec2 from_edge = min(v_at, 1.0 - v_at) / pixel;\n"
    "  float line = outline.a * clamp(side.w + 0.5 - min(from_edge.x, from_edge.y), 0.0, 1.0);\n"
    "  float tinted = dot(v_side, side.xyz) > 0.5 ? tint.a : 0.0;\n"
    /* The outline over the tint, premultiplied by its opacity as the pipeline blends it. */
    "  frag = vec4(outline.rgb, 1.0) * line + vec4(tint.rgb, 1.0) * tinted * (1.0 - line);\n"
    "}\n";

bool block_mark_init(BlockMarkRenderer *renderer)
{
    sg_shader shader = sg_make_shader(&(sg_shader_desc){
        .vertex_func.source = MARK_VS,
        .fragment_func.source = MARK_FS,
        .uniform_blocks[0] = {
            .stage = SG_SHADERSTAGE_VERTEX,
            .size = sizeof(BlockMarkPlacement),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_MAT4, .glsl_name = "view_proj" },
                [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "corner" },
                [2] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "size" },
                [3] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "lean" },
            },
        },
        .uniform_blocks[1] = {
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .size = sizeof(BlockMarkShade),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "outline" },
                [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "tint" },
                [2] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "side" },
            },
        },
        .label = "block mark shader",
    });
    /* Before the pipeline: where sokol validates, as with its assertions on, it ends the process at a pipeline of
       a shader that did not compile or link. */
    if (sg_query_shader_state(shader) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "block mark: the GPU refused its shader\n");
        return false;
    }
    sg_pipeline_desc desc = {
        .shader = shader,
        .colors[0] = {
            .pixel_format = WORLD_COLOUR_FORMAT,
            .blend = {
                .enabled = true,
                .src_factor_rgb = SG_BLENDFACTOR_ONE,
                .dst_factor_rgb = SG_BLENDFACTOR_ONE_MINUS_SRC_ALPHA,
                .src_factor_alpha = SG_BLENDFACTOR_ONE,
                .dst_factor_alpha = SG_BLENDFACTOR_ONE_MINUS_SRC_ALPHA,
            },
        },
        .depth = { .pixel_format = WORLD_DEPTH_FORMAT, .compare = SG_COMPAREFUNC_LESS },
        .sample_count = 1,
        .cull_mode = SG_CULLMODE_BACK,
        .face_winding = SG_FACEWINDING_CCW,
        .label = "block mark pipeline",
    };
    renderer->pipeline = sg_make_pipeline(&desc);
    if (sg_query_pipeline_state(renderer->pipeline) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "block mark: the GPU refused its pipeline\n");
        return false;
    }
    desc.depth.compare = SG_COMPAREFUNC_GREATER_EQUAL;
    desc.label = "block mark hidden pipeline";
    renderer->hidden_pipeline = sg_make_pipeline(&desc);
    if (sg_query_pipeline_state(renderer->hidden_pipeline) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "block mark: the GPU refused its hidden pipeline\n");
        return false;
    }
    return true;
}

void block_mark_draw(const BlockMarkRenderer *renderer, const BlockMark *mark)
{
    sg_apply_pipeline(renderer->pipeline);
    sg_apply_uniforms(0, &SG_RANGE(mark->placement));
    sg_apply_uniforms(1, &SG_RANGE(mark->shade));
    sg_draw(0, BOX_VERTICES, 1);
    if (mark->over_ground) {
        BlockMarkShade hidden = mark->shade;
        hidden.tint[3] = 0.0f;
        hidden.outline[3] *= 0.65f;
        sg_apply_pipeline(renderer->hidden_pipeline);
        sg_apply_uniforms(0, &SG_RANGE(mark->placement));
        sg_apply_uniforms(1, &SG_RANGE(hidden));
        sg_draw(0, BOX_VERTICES, 1);
    }
}
