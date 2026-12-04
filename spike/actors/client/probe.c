#include "probe.h"

#include <math.h>
#include <stdint.h>
#include <stdio.h>

#include "gl_direct.h"
#include "shot.h"
#include "sokol_gfx.h"
#include "surface.h"

enum { TEXELS = 4 };

// Each beyond half-float range or precision, so a texture quietly stored at 16 bits fails.
#define EXPECTED                                                           \
    X(1000.25, -3.75, 0.5, 2.0)                                            \
    X(65537.0, 0.1, -12345.678, 0.333333343)                               \
    X(-65537.0, 2049.5, 1.0e-5, 7.0)                                       \
    X(123456.5, -0.0001, 3.14159274, -1.0)

static const float expected[TEXELS][4] = {
#define X(a, b, c, d) {(float)(a), (float)(b), (float)(c), (float)(d)},
    EXPECTED
#undef X
};

#define STRINGIFY(x) #x
#define X(a, b, c, d) "  vec4(" STRINGIFY(a) ", " STRINGIFY(b) ", " STRINGIFY(c) ", " STRINGIFY(d) "),\n"
static const char *vs =
    "#version 410\n"
    "uniform sampler2D texels;\n"
    // One entry more than it needs, so EXPECTED's trailing comma stays valid GLSL.
    "const vec4 expected[5] = vec4[5](\n" EXPECTED "  vec4(0.0)\n"
    ");\n"
    "const vec2 corners[6] = vec2[6](vec2(0, 0), vec2(1, 0), vec2(1, 1), vec2(0, 0), vec2(1, 1), vec2(0, 1));\n"
    "flat out vec3 v_color;\n"
    "void main() {\n"
    "  vec4 got = texelFetch(texels, ivec2(gl_InstanceID, 0), 0);\n"
    "  vec4 want = expected[gl_InstanceID];\n"
    "  bool exact = all(lessThanEqual(abs(got - want), 1e-6 * max(vec4(1.0), abs(want))));\n"
    "  v_color = exact ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0);\n"
    "  vec2 corner = corners[gl_VertexID];\n"
    "  float x0 = -1.0 + 0.5 * float(gl_InstanceID);\n"
    "  gl_Position = vec4(x0 + corner.x * 0.5, corner.y * 2.0 - 1.0, 0.0, 1.0);\n"
    "}\n";
#undef X

static const char *fs =
    "#version 410\n"
    "flat in vec3 v_color;\n"
    "out vec4 frag;\n"
    "void main() { frag = vec4(v_color, 1.0); }\n";

ProbeResult probe_vertex_fetch(void) {
    ProbeResult result = {
        .format_samples = sg_query_pixelformat(SG_PIXELFORMAT_RGBA32F).sample,
        .texels = TEXELS,
        .renderer = (const char *)glGetString(GL_RENDERER),
        .version = (const char *)glGetString(GL_VERSION),
    };
    glGetIntegerv(GL_MAX_VERTEX_TEXTURE_IMAGE_UNITS, &result.vertex_units);
    if (!result.format_samples || result.vertex_units < 1) return result;

    sg_image image = sg_make_image(&(sg_image_desc){
        .width = TEXELS,
        .height = 1,
        .pixel_format = SG_PIXELFORMAT_RGBA32F,
        .data = SG_RANGE(expected),
        .label = "probe texels",
    });
    sg_view view = sg_make_view(&(sg_view_desc){.texture.image = image});
    sg_sampler sampler = sg_make_sampler(&(sg_sampler_desc){
        .min_filter = SG_FILTER_NEAREST,
        .mag_filter = SG_FILTER_NEAREST,
    });
    sg_shader shader = sg_make_shader(&(sg_shader_desc){
        .vertex_func.source = vs,
        .fragment_func.source = fs,
        .views[0].texture = {
            .stage = SG_SHADERSTAGE_VERTEX,
            .image_type = SG_IMAGETYPE_2D,
            .sample_type = SG_IMAGESAMPLETYPE_UNFILTERABLE_FLOAT,
        },
        .samplers[0] = {.stage = SG_SHADERSTAGE_VERTEX, .sampler_type = SG_SAMPLERTYPE_NONFILTERING},
        .texture_sampler_pairs[0] = {
            .stage = SG_SHADERSTAGE_VERTEX, .view_slot = 0, .sampler_slot = 0, .glsl_name = "texels",
        },
        .label = "probe shader",
    });
    sg_pipeline pipeline = sg_make_pipeline(&(sg_pipeline_desc){.shader = shader, .label = "probe pipeline"});

    sg_begin_pass(&(sg_pass){
        .action.colors[0] = {.load_action = SG_LOADACTION_CLEAR, .clear_value = {0, 0, 0, 1}},
        .swapchain = surface_swapchain(),
    });
    sg_apply_pipeline(pipeline);
    sg_apply_bindings(&(sg_bindings){.views[0] = view, .samplers[0] = sampler});
    sg_draw(0, 6, TEXELS);
    sg_end_pass();

    int width = surface_width(), height = surface_height();
    for (int i = 0; i < TEXELS; i++) {
        uint8_t pixel[4];
        shot_read((2 * i + 1) * width / (2 * TEXELS), height / 2, 1, 1, pixel);
        result.texels_ok += pixel[0] < 64 && pixel[1] > 192;
    }
    sg_destroy_pipeline(pipeline);
    sg_destroy_shader(shader);
    sg_destroy_sampler(sampler);
    sg_destroy_view(view);
    sg_destroy_image(image);
    return result;
}

bool probe_ok(const ProbeResult *result) {
    return result->format_samples && result->vertex_units >= 1 && result->texels_ok == result->texels;
}

void probe_describe(const ProbeResult *result, char *out, int size) {
    snprintf(out, (size_t)size, "vertex fetch RGBA32F: %s (%d of %d texels exact; sampleable %s; %d vertex texture units; %s; GL %s)",
             probe_ok(result) ? "OK" : "FAILED", result->texels_ok, result->texels,
             result->format_samples ? "yes" : "no", result->vertex_units, result->renderer ? result->renderer : "?",
             result->version ? result->version : "?");
}
