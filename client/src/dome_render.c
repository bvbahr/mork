#include "dome_render.h"

#include <math.h>
#include <stdio.h>

#include "light_check.h"
#include "world_target.h"

/* The camera's axes, `right` and `up` as long as the picture reaches from its middle at a depth of 1; and in the fourth
   of `forward`, how bright the stars are. */
typedef struct DomeView {
    float right[4];
    float up[4];
    float forward[4];
} DomeView;

/* One triangle that covers the screen, at the far plane. The way a pixel looks goes straight across the screen until it
   is made as long as 1, so the corners' ways give every pixel's. */
static const char *const DOME_VS = "#version 430\n"
                                   "uniform vec4 right;\n"
                                   "uniform vec4 up;\n"
                                   "uniform vec4 forward;\n"
                                   "out vec3 v_way;\n"
                                   "flat out float v_stars;\n"
                                   "void main() {\n"
                                   "  vec2 at = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2) * 2.0 - 1.0;\n"
                                   "  v_way = forward.xyz + right.xyz * at.x + up.xyz * at.y;\n"
                                   "  v_stars = forward.w;\n"
                                   "  gl_Position = vec4(at, 1.0, 1.0);\n"
                                   "}\n";

/* Stars: one square in 125 of a lattice over the sky has one, and none near the horizon. The clouds: two
   layers of the lattice's thickness, each beginning where there is more of it than the last, brighter toward the sun and
   where they are thin; an edge is as soft as a pixel is wide, or it would show steps. A cloud lets some of the sky behind
   it through, but of a star only as much as it leaves uncovered: `stars` comes out as what is left of them.

   The dither, against bands: up to half a step of 255 either way before the target rounds the colour, by the pixel alone,
   so that a sky that stands still does not flicker. What would be shown black stays black, and nothing else becomes so. */
static const char *const DOME_FS =
    "in vec3 v_way;\n"
    "flat in float v_stars;\n"
    "out vec4 frag;\n"
    "float star(vec3 way) {\n"
    "  vec2 at = way.xz / (way.y + 0.35) * 90.0;\n"
    "  uvec2 square = uvec2(ivec2(floor(at)));\n"
    "  uint x = square.x + 1024u * square.y;\n"
    "  x ^= x >> 16; x *= 0x7feb352du; x ^= x >> 15; x *= 0x846ca68bu; x ^= x >> 16;\n"
    "  float spot = smoothstep(0.35, 0.10, length(fract(at) - 0.5));\n"
    "  return x % 125u == 0u ? spot * smoothstep(0.10, 0.40, way.y) : 0.0;\n"
    "}\n"
    "#ifdef CLOUDS\n"
    "uniform vec4 sun;\n"
    "uniform vec4 cloud_light;\n"
    "uniform vec4 cloud_dark;\n"
    "uniform sampler2D lattice;\n"
    "vec3 clouded(vec3 behind, vec3 way, inout float stars) {\n"
    "  vec2 at = way.xz / (max(way.y, 0.0) + 0.16) * vec2(3.2, 5.0);\n"
    "  vec2 wide = fwidth(at);\n"
    "  float over = smoothstep(cloud_dark.w, cloud_dark.w + 0.24, way.y);\n"
    "  if (over <= 0.0) { return behind; }\n"
    "  vec2 square = floor(at), f = at - square;\n"
    "  vec4 corner = texelFetch(lattice, ivec2(square) & 63, 0) * 2.0;\n"
    "  float mid = f.x > f.y ? corner.y : corner.z;\n"
    "  float n = corner.x * (1.0 - max(f.x, f.y)) + mid * abs(f.x - f.y) + corner.w * min(f.x, f.y);\n"
    "  vec2 steep = abs(f.x > f.y ? vec2(mid - corner.x, corner.w - mid) : vec2(corner.w - mid, mid - corner.x));\n"
    "  float clear = 1.0 - cloud_light.w, edge = dot(steep, wide) * 1.2 + 0.004;\n"
    "  float covered = smoothstep(clear, clear + edge, n);\n"
    "  stars *= 1.0 - covered * over;\n"
    "  float thick = 0.45 * covered\n"
    "              + 0.30 * smoothstep(clear + 0.09, clear + 0.09 + edge, n);\n"
    "  float lit = clamp(0.45 + 0.55 * dot(way, sun.xyz) + 0.5 * (0.5 - thick), 0.0, 1.0);\n"
    "  return mix(behind, mix(cloud_dark.rgb, cloud_light.rgb, lit), thick * over * 0.75);\n"
    "}\n"
    "#endif\n"
    "void main() {\n"
    "  vec3 way = normalize(v_way);\n"
    "  vec3 colour = dome_colour(way);\n"
    "  float stars = v_stars > 0.0 && way.y > 0.10 ? v_stars * star(way) : 0.0;\n"
    "#ifdef CLOUDS\n"
    "  colour = clouded(colour, way, stars);\n"
    "#endif\n"
    "  colour += vec3(0.40, 0.46, 0.55) * stars;\n"
    "#ifdef DITHER\n"
    "  const float STEP = 1.0 / 255.0;\n"
    "  float noise = fract(52.9829189 * fract(dot(floor(gl_FragCoord.xy), vec2(0.06711056, 0.00583715)))) - 0.5;\n"
    "  colour = mix(colour, max(colour + noise * STEP, STEP), greaterThan(colour, vec3(0.5 * STEP)));\n"
    "#endif\n"
    "  frag = vec4(colour, 1.0);\n"
    "}\n";

static bool make_lattice(DomeRenderer *renderer)
{
    static CloudLattice lattice;
    dome_cloud_lattice(lattice);
    sg_image image = sg_make_image(&(sg_image_desc){
        .width = CLOUD_SIDE,
        .height = CLOUD_SIDE,
        .pixel_format = SG_PIXELFORMAT_RGBA16,
        .data = SG_RANGE(lattice),
        .label = "dome clouds",
    });
    renderer->lattice = sg_make_view(&(sg_view_desc){ .texture.image = image });
    renderer->sampler = sg_make_sampler(&(sg_sampler_desc){ .label = "dome clouds" });
    if (sg_query_image_state(image) != SG_RESOURCESTATE_VALID
        || sg_query_view_state(renderer->lattice) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "dome: the GPU refused the clouds\n");
        return false;
    }
    return true;
}

bool dome_init(DomeRenderer *renderer, const DaylightLook *look, bool checked)
{
    bool clouds = look->clouds;
    *renderer = (DomeRenderer){ .clouds = clouds };
    if (clouds && !make_lattice(renderer)) {
        return false;
    }
    static char fragment[8192];
    int written = snprintf(fragment, sizeof fragment, "#version 430\n%s%s" DOME_GLSL "%s", clouds ? "#define CLOUDS\n" : "",
                           look->dither ? "#define DITHER\n" : "", DOME_FS);
    if (written < 0 || (size_t)written >= sizeof fragment) {
        fprintf(stderr, "dome: its fragment stage is past its %zu bytes\n", sizeof fragment);
        return false;
    }
    sg_shader_desc source = {
        .vertex_func.source = DOME_VS,
        .fragment_func.source = fragment,
        .uniform_blocks[0] = {
            .stage = SG_SHADERSTAGE_VERTEX,
            .size = sizeof(DomeView),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "right" },
                [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "up" },
                [2] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "forward" },
            },
        },
        .uniform_blocks[1] = {
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .size = sizeof(DomeUniforms),
            .glsl_uniforms[0] = DOME_UNIFORMS,
        },
        .label = "dome shader",
    };
    if (clouds) {
        source.uniform_blocks[2] = (sg_shader_uniform_block){
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .size = sizeof(CloudUniforms),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "sun" },
                [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "cloud_light" },
                [2] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "cloud_dark" },
            },
        };
        source.views[0].texture = (sg_shader_texture_view){
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .image_type = SG_IMAGETYPE_2D,
            .sample_type = SG_IMAGESAMPLETYPE_FLOAT,
        };
        source.samplers[0] = (sg_shader_sampler){
            .stage = SG_SHADERSTAGE_FRAGMENT, .sampler_type = SG_SAMPLERTYPE_FILTERING,
        };
        source.texture_sampler_pairs[0] = (sg_shader_texture_sampler_pair){
            .stage = SG_SHADERSTAGE_FRAGMENT, .view_slot = 0, .sampler_slot = 0, .glsl_name = "lattice",
        };
    }
    sg_shader shader = sg_make_shader(&source);
    /* Before the pipeline, as in block_mark_render.c. */
    if (sg_query_shader_state(shader) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "dome: the GPU refused its shader\n");
        return false;
    }
    sg_pipeline_desc desc = {
        .shader = shader,
        .color_count = checked ? 3 : 1,
        .colors[0].pixel_format = WORLD_COLOUR_FORMAT,
        /* The far plane is what the pass was cleared to: a pixel still there shows the sky. */
        .depth = { .pixel_format = WORLD_DEPTH_FORMAT, .compare = SG_COMPAREFUNC_LESS_EQUAL },
        .sample_count = 1,
        .label = "dome pipeline",
    };
    if (checked) {
        desc.colors[1].pixel_format = LIGHT_CHECK_FORMAT;
        desc.colors[2].pixel_format = LIGHT_CHECK_PART_FORMAT;
        desc.colors[1].write_mask = desc.colors[2].write_mask = SG_COLORMASK_NONE;
    }
    renderer->pipeline = sg_make_pipeline(&desc);
    if (sg_query_pipeline_state(renderer->pipeline) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "dome: the GPU refused its pipeline\n");
        return false;
    }
    return true;
}

void dome_draw(const DomeRenderer *renderer, const Dome *dome, const Camera *camera, float aspect)
{
    /* The axes camera_view_projection looks along. */
    const float *f = camera->forward;
    float level = sqrtf(f[0] * f[0] + f[2] * f[2]), tall = tanf(camera->fov_y * 0.5f), wide = tall * aspect;
    const float right[3] = { -f[2] / level, 0.0f, f[0] / level };
    const DomeView view = {
        .right = { right[0] * wide, 0.0f, right[2] * wide },
        .up = { -right[2] * f[1] * tall, (right[2] * f[0] - right[0] * f[2]) * tall, right[0] * f[1] * tall },
        .forward = { f[0], f[1], f[2], dome->stars },
    };
    sg_apply_pipeline(renderer->pipeline);
    if (renderer->clouds) {
        sg_apply_bindings(&(sg_bindings){ .views[0] = renderer->lattice, .samplers[0] = renderer->sampler });
    }
    sg_apply_uniforms(0, &SG_RANGE(view));
    sg_apply_uniforms(1, &SG_RANGE(dome->uniforms));
    if (renderer->clouds) {
        sg_apply_uniforms(2, &SG_RANGE(dome->clouds));
    }
    sg_draw(0, 3, 1);
}
