#include "world_target.h"

#include <stdio.h>
#include <string.h>

#include "light_check.h"

/* One triangle that covers the screen, made from the vertex index alone. */
static const char *const BLIT_VS = "#version 410\n"
                                   "out vec2 v_uv;\n"
                                   "void main() {\n"
                                   "  vec2 corner = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);\n"
                                   "  v_uv = corner;\n"
                                   "  gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);\n"
                                   "}\n";

/* The tone and the dither of the light's trial (tone.h) are defined where they are on. */
static const char *const BLIT_FS = "uniform sampler2D world;\n"
                                   "in vec2 v_uv;\n"
                                   "out vec4 frag;\n"
                                   "#ifdef TONE\n"
                                   "uniform vec4 grade;\n"
                                   "uniform vec4 tint;\n"
                                   "#endif\n"
                                   "void main() {\n"
                                   "  frag = texture(world, v_uv);\n"
                                   "#ifdef TONE\n"
                                   "  frag.rgb = toned(grade, tint, frag.rgb);\n"
                                   "#endif\n"
                                   "#ifdef DITHER\n"
                                   "  frag.rgb = dithered(frag.rgb, gl_FragCoord.xy);\n"
                                   "#endif\n"
                                   "}\n";

/* The blit's shader with what `look` puts over the world, or none, after saying why. */
static sg_shader make_blit_shader(const DaylightLook *look)
{
    static char fragment[4096];
    bool changes = look->tone || look->dither;
    int written = snprintf(fragment, sizeof fragment, "#version 410\n%s%s%s%s%s", look->tone ? "#define TONE\n" : "",
                           look->no_darker ? "#define TONE_NO_DARKER\n" : "", look->dither ? "#define DITHER\n" : "",
                           changes ? TONE_GLSL : "", BLIT_FS);
    if (written < 0 || (size_t)written >= sizeof fragment) {
        fprintf(stderr, "world: the blit's fragment stage is past its %zu bytes\n", sizeof fragment);
        return (sg_shader){ SG_INVALID_ID };
    }
    sg_shader_desc source = {
        .vertex_func.source = BLIT_VS,
        .fragment_func.source = fragment,
        .views[0].texture = {
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .image_type = SG_IMAGETYPE_2D,
            .sample_type = SG_IMAGESAMPLETYPE_FLOAT,
        },
        .samplers[0] = { .stage = SG_SHADERSTAGE_FRAGMENT, .sampler_type = SG_SAMPLERTYPE_FILTERING },
        .texture_sampler_pairs[0] = {
            .stage = SG_SHADERSTAGE_FRAGMENT, .view_slot = 0, .sampler_slot = 0, .glsl_name = "world",
        },
        .label = "world blit shader",
    };
    if (look->tone) {
        source.uniform_blocks[0] = (sg_shader_uniform_block){
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .size = sizeof(ToneUniforms),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "grade" },
                [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "tint" },
            },
        };
    }
    return sg_make_shader(&source);
}

/* The picture the shots of the world are taken of, where they are not the target itself. */
static bool make_shown(WorldTarget *target, sg_shader blit)
{
    target->shown = sg_make_image(&(sg_image_desc){
        .usage.color_attachment = true,
        .width = target->width,
        .height = target->height,
        .pixel_format = WORLD_COLOUR_FORMAT,
        .label = "world as shown",
    });
    target->shown_attachment = sg_make_view(&(sg_view_desc){ .color_attachment.image = target->shown });
    target->shown_blit = sg_make_pipeline(&(sg_pipeline_desc){
        .shader = blit,
        .colors[0].pixel_format = WORLD_COLOUR_FORMAT,
        .depth.pixel_format = SG_PIXELFORMAT_NONE,
        .sample_count = 1,
        .label = "world shown pipeline",
    });
    return sg_query_view_state(target->shown_attachment) == SG_RESOURCESTATE_VALID
        && sg_query_pipeline_state(target->shown_blit) == SG_RESOURCESTATE_VALID;
}

bool world_target_init(WorldTarget *target, const MorkViewSettings *view, const DaylightLook *look, bool checked)
{
    int width = (int)view->render_width, height = (int)view->render_height;
    memset(target, 0, sizeof *target);
    target->width = width;
    target->height = height;
    target->colour = sg_make_image(&(sg_image_desc){
        .usage.color_attachment = true,
        .width = width,
        .height = height,
        .pixel_format = WORLD_COLOUR_FORMAT,
        .label = "world colour",
    });
    target->depth = sg_make_image(&(sg_image_desc){
        .usage.depth_stencil_attachment = true,
        .width = width,
        .height = height,
        .pixel_format = WORLD_DEPTH_FORMAT,
        .label = "world depth",
    });
    target->colour_attachment = sg_make_view(&(sg_view_desc){ .color_attachment.image = target->colour });
    target->depth_attachment = sg_make_view(&(sg_view_desc){ .depth_stencil_attachment.image = target->depth });
    target->colour_texture = sg_make_view(&(sg_view_desc){ .texture.image = target->colour });
    target->sampler = sg_make_sampler(&(sg_sampler_desc){
        .min_filter = SG_FILTER_LINEAR,
        .mag_filter = SG_FILTER_LINEAR,
        .wrap_u = SG_WRAP_CLAMP_TO_EDGE,
        .wrap_v = SG_WRAP_CLAMP_TO_EDGE,
    });
    sg_shader blit = make_blit_shader(look);
    target->blit = sg_make_pipeline(&(sg_pipeline_desc){ .shader = blit, .label = "world blit pipeline" });
    target->toned = look->tone;
    target->tone = tone_uniforms(look->state, view->light_exponent, view->max_light);
    if (sg_query_image_state(target->colour) != SG_RESOURCESTATE_VALID
        || sg_query_image_state(target->depth) != SG_RESOURCESTATE_VALID
        || sg_query_pipeline_state(target->blit) != SG_RESOURCESTATE_VALID
        || ((look->tone || look->dither) && !make_shown(target, blit))) {
        fprintf(stderr, "world: the GPU refused the %dx%d target or its blit\n", width, height);
        return false;
    }
    if (checked) {
        target->check = sg_make_image(&(sg_image_desc){
            .usage.color_attachment = true,
            .width = width,
            .height = height,
            .pixel_format = LIGHT_CHECK_FORMAT,
            .label = "world light check",
        });
        target->check_attachment = sg_make_view(&(sg_view_desc){ .color_attachment.image = target->check });
        target->check_part = sg_make_image(&(sg_image_desc){
            .usage.color_attachment = true,
            .width = width,
            .height = height,
            .pixel_format = LIGHT_CHECK_PART_FORMAT,
            .label = "world light check part",
        });
        target->check_part_attachment = sg_make_view(&(sg_view_desc){ .color_attachment.image = target->check_part });
        if (sg_query_image_state(target->check) != SG_RESOURCESTATE_VALID
            || sg_query_view_state(target->check_attachment) != SG_RESOURCESTATE_VALID
            || sg_query_image_state(target->check_part) != SG_RESOURCESTATE_VALID
            || sg_query_view_state(target->check_part_attachment) != SG_RESOURCESTATE_VALID) {
            fprintf(stderr, "world: the GPU refused the %dx%d target of the light check\n", width, height);
            return false;
        }
    }
    return true;
}

void world_target_begin(const WorldTarget *target, sg_color sky)
{
    sg_begin_pass(&(sg_pass){
        .action = {
            .colors[0] = { .load_action = SG_LOADACTION_CLEAR, .clear_value = sky },
            .colors[1] = { .load_action = SG_LOADACTION_CLEAR, .clear_value = { LIGHT_CHECK_NOTHING, 0, 0, 0 } },
            .colors[2] = { .load_action = SG_LOADACTION_CLEAR, .clear_value = { 0, 0, 0, 0 } },
            .depth = { .load_action = SG_LOADACTION_CLEAR, .clear_value = 1.0f },
        },
        .attachments = {
            .colors = { target->colour_attachment, target->check_attachment, target->check_part_attachment },
            .depth_stencil = target->depth_attachment,
        },
        .label = "world pass",
    });
}

/* Draws the world over the viewport of the pass, by the blit `pipeline` made for the pass. */
static void draw_blit(const WorldTarget *target, sg_pipeline pipeline)
{
    sg_apply_pipeline(pipeline);
    sg_apply_bindings(&(sg_bindings){ .views[0] = target->colour_texture, .samplers[0] = target->sampler });
    if (target->toned) {
        sg_apply_uniforms(0, &SG_RANGE(target->tone));
    }
    sg_draw(0, 3, 1);
}

void world_target_blit(const WorldTarget *target, int window_width, int window_height)
{
    float scale_x = (float)window_width / (float)target->width;
    float scale_y = (float)window_height / (float)target->height;
    float scale = scale_x < scale_y ? scale_x : scale_y;
    float width = (float)target->width * scale, height = (float)target->height * scale;
    sg_apply_viewportf(((float)window_width - width) / 2, ((float)window_height - height) / 2, width, height, true);
    draw_blit(target, target->blit);
    sg_apply_viewport(0, 0, window_width, window_height, true);
}

sg_image world_target_shown(const WorldTarget *target)
{
    if (target->shown.id == SG_INVALID_ID) {
        return target->colour;
    }
    sg_begin_pass(&(sg_pass){
        .action.colors[0].load_action = SG_LOADACTION_DONTCARE,
        .attachments.colors[0] = target->shown_attachment,
        .label = "world shown pass",
    });
    draw_blit(target, target->shown_blit);
    sg_end_pass();
    return target->shown;
}
