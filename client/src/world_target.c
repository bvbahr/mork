#include "world_target.h"

#include <stdio.h>
#include <string.h>

#include "light_check.h"
#include "look.h"

/* One triangle that covers the screen, made from the vertex index alone. */
static const char *const BLIT_VS = "#version 410\n"
                                   "out vec2 v_uv;\n"
                                   "void main() {\n"
                                   "  vec2 corner = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);\n"
                                   "  v_uv = corner;\n"
                                   "  gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);\n"
                                   "}\n";

static const char *const BLIT_FS = "#version 410\n"
                                   "uniform sampler2D world;\n"
                                   "in vec2 v_uv;\n"
                                   "out vec4 frag;\n"
                                   "void main() {\n"
                                   "  frag = texture(world, v_uv);\n"
                                   "}\n";

static sg_pipeline make_blit_pipeline(void)
{
    sg_shader shader = sg_make_shader(&(sg_shader_desc){
        .vertex_func.source = BLIT_VS,
        .fragment_func.source = BLIT_FS,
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
    });
    return sg_make_pipeline(&(sg_pipeline_desc){ .shader = shader, .label = "world blit pipeline" });
}

bool world_target_supported(void)
{
    return sg_query_backend() == SG_BACKEND_GLCORE;
}

/* The target's own at several samples a pixel. */
static bool make_many(WorldTarget *target, bool checked)
{
    if (checked) {
        fprintf(stderr, "world: the light check reads no target of several samples\n");
        return false;
    }
    sg_image_desc colour = {
        .usage.color_attachment = true,
        .width = target->width,
        .height = target->height,
        .sample_count = look_samples(),
        .pixel_format = WORLD_COLOUR_FORMAT,
        .label = "world colour, many samples",
    };
    sg_image_desc depth = colour;
    depth.usage = (sg_image_usage){ .depth_stencil_attachment = true };
    depth.pixel_format = WORLD_DEPTH_FORMAT;
    depth.label = "world depth, many samples";
    target->many_colour = sg_make_image(&colour);
    target->many_depth = sg_make_image(&depth);
    target->many_colour_attachment = sg_make_view(&(sg_view_desc){ .color_attachment.image = target->many_colour });
    target->many_depth_attachment =
        sg_make_view(&(sg_view_desc){ .depth_stencil_attachment.image = target->many_depth });
    target->resolve_attachment = sg_make_view(&(sg_view_desc){ .resolve_attachment.image = target->colour });
    if (sg_query_view_state(target->many_colour_attachment) != SG_RESOURCESTATE_VALID
        || sg_query_view_state(target->many_depth_attachment) != SG_RESOURCESTATE_VALID
        || sg_query_view_state(target->resolve_attachment) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "world: the GPU refused the %dx%d target of %d samples\n", target->width, target->height,
                look_samples());
        return false;
    }
    return true;
}

bool world_target_init(WorldTarget *target, int width, int height, bool checked)
{
    memset(target, 0, sizeof *target);
    target->width = width;
    target->height = height;
    target->colour = sg_make_image(&(sg_image_desc){
        .usage = { .color_attachment = true, .resolve_attachment = look_samples() > 1 },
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
    target->blit = make_blit_pipeline();
    if (sg_query_image_state(target->colour) != SG_RESOURCESTATE_VALID
        || sg_query_image_state(target->depth) != SG_RESOURCESTATE_VALID
        || sg_query_pipeline_state(target->blit) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "world: the GPU refused the %dx%d target or its blit\n", width, height);
        return false;
    }
    if (look_samples() > 1 && !make_many(target, checked)) {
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
        if (sg_query_image_state(target->check) != SG_RESOURCESTATE_VALID
            || sg_query_view_state(target->check_attachment) != SG_RESOURCESTATE_VALID) {
            fprintf(stderr, "world: the GPU refused the %dx%d target of the light check\n", width, height);
            return false;
        }
    }
    return true;
}

void world_target_begin(const WorldTarget *target, sg_color sky)
{
    bool many = target->resolve_attachment.id != SG_INVALID_ID;
    sg_begin_pass(&(sg_pass){
        .action = {
            .colors[0] = {
                .load_action = SG_LOADACTION_CLEAR,
                .store_action = many ? SG_STOREACTION_DONTCARE : SG_STOREACTION_STORE,
                .clear_value = sky,
            },
            .colors[1] = { .load_action = SG_LOADACTION_CLEAR, .clear_value = { LIGHT_CHECK_NOTHING, 0, 0, 0 } },
            .depth = { .load_action = SG_LOADACTION_CLEAR, .clear_value = 1.0f },
        },
        .attachments = {
            .colors = { many ? target->many_colour_attachment : target->colour_attachment, target->check_attachment },
            .resolves[0] = target->resolve_attachment,
            .depth_stencil = many ? target->many_depth_attachment : target->depth_attachment,
        },
        .label = "world pass",
    });
}

void world_target_blit(const WorldTarget *target, int window_width, int window_height)
{
    float scale_x = (float)window_width / (float)target->width;
    float scale_y = (float)window_height / (float)target->height;
    float scale = scale_x < scale_y ? scale_x : scale_y;
    float width = (float)target->width * scale, height = (float)target->height * scale;
    sg_apply_viewportf(((float)window_width - width) / 2, ((float)window_height - height) / 2, width, height, true);
    if (!look_show(target)) {
        sg_apply_pipeline(target->blit);
        sg_apply_bindings(&(sg_bindings){ .views[0] = target->colour_texture, .samplers[0] = target->sampler });
        sg_draw(0, 3, 1);
    }
    sg_apply_viewport(0, 0, window_width, window_height, true);
}
