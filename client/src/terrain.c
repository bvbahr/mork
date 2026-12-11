#include "terrain.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "world_target.h"

#ifdef SOKOL_GLCORE
/* The storage block limit is core GL past what GL/gl.h declares, so its prototype is asked for. */
#define GL_GLEXT_PROTOTYPES
#include <GL/gl.h>

/* The largest storage buffer a shader may read: GL guarantees only 16 MiB, short of a view distance's pages. */
static uint64_t storage_block_limit(void)
{
    GLint64 most = 0;
    glGetInteger64v(GL_MAX_SHADER_STORAGE_BLOCK_SIZE, &most);
    return most > 0 ? (uint64_t)most : 0;
}
#else
static uint64_t storage_block_limit(void)
{
    return 0;
}
#endif

constexpr size_t PAGE_BYTES = (size_t)MORK_PAGE_QUADS * MORK_QUAD_WORDS * sizeof(uint32_t);
constexpr uint32_t PAGE_RUNS = MORK_PAGE_QUADS / MORK_RUN_QUADS;
/* A page's header: its chunk's position, and its quad count with its runs' facings above it. */
constexpr size_t HEADER_INTS = 4;
constexpr size_t HEADER_BYTES = HEADER_INTS * sizeof(int32_t);
constexpr uint32_t FACINGS_MASK = (1u << MORK_FACES) - 1;
/* A quad is an instance of a strip of two triangles: the instance names the quad and the vertex its
   corner, so the vertex stage runs once a corner. What terrain costs the GPU is how often that
   stage runs (L-GD2FKL5WRNUN7H5R). */
constexpr int QUAD_VERTICES = 4;

/* The header's constants, spelled into the shaders' source. */
#define GLSL_TEXT(x) #x
#define GLSL_VALUE(x) GLSL_TEXT(x)

static const char *const TERRAIN_VS =
    "#version 430\n"
    "const uint PAGE_QUADS = " GLSL_VALUE(MORK_PAGE_QUADS) "u;\n"
    "const uint RUN_QUADS = " GLSL_VALUE(MORK_RUN_QUADS) "u;\n"
    "const uint PAGE_RUNS = PAGE_QUADS / RUN_QUADS;\n"
    "const uint COUNT_MASK = (1u << " GLSL_VALUE(MORK_PAGE_COUNT_BITS) ") - 1u;\n"
    "const uint QUAD_WORDS = " GLSL_VALUE(MORK_QUAD_WORDS) "u;\n"
    "const float CHUNK_METRES = float(" GLSL_VALUE(MORK_CHUNK_EDGE_METRES) ");\n"
    "const float VOXEL_METRES = CHUNK_METRES / float(" GLSL_VALUE(MORK_CHUNK_EDGE_VOXELS) ");\n"
    /* The strip's vertices, by corner: triangles 1 2 0 and 0 2 3, split along the diagonal from
       corner 0, which light is interpolated across. */
    "const uint CORNERS[4] = uint[4](1u, 2u, 0u, 3u);\n"
    "layout(std430, binding = 0) readonly buffer Quads { uint quads[]; };\n"
    "layout(std430, binding = 1) readonly buffer Headers { ivec4 headers[]; };\n"
    "layout(std430, binding = 2) readonly buffer Drawn { uint drawn[]; };\n"
    "uniform mat4 view_proj;\n"
    "uniform ivec4 eye_chunk;\n"
    "uniform vec4 eye_offset;\n"
    /* The corner's sky light, block light and ambient occlusion. */
    "out vec3 v_light;\n"
    /* Relative to the camera, which with the camera's offset in its chunk is the world voxel's place:
       no varying more (L-Q3SNOLQFDSZW5XB5). */
    "out vec3 v_seen;\n"
    /* The block, and above it the steps coarser than every voxel the quad was meshed at. */
    "flat out uint v_block;\n"
    "flat out uint v_face;\n"
    "void main() {\n"
    "  uint quad = uint(gl_InstanceID);\n"
    "  uint run = drawn[quad / RUN_QUADS];\n"
    "  uint page = run / PAGE_RUNS;\n"
    "  uint slot = run % PAGE_RUNS * RUN_QUADS + quad % RUN_QUADS;\n"
    "  ivec4 header = headers[page];\n"
    "  v_light = vec3(0.0);\n"
    "  v_seen = vec3(0.0);\n"
    "  v_block = 0u;\n"
    "  v_face = 0u;\n"
    /* Past the page's quads: every vertex of the quad lands on one point, so nothing is drawn. */
    "  if (slot >= (uint(header.w) & COUNT_MASK)) {\n"
    "    gl_Position = vec4(0.0, 0.0, 0.0, 1.0);\n"
    "    return;\n"
    "  }\n"
    "  uint at = (page * PAGE_QUADS + slot) * QUAD_WORDS;\n"
    "  uint shape = quads[at];\n"
    "  uint look = quads[at + 1u];\n"
    "  uint light = quads[at + 2u];\n"
    "  uint face = shape >> 15 & 7u;\n"
    "  uint axis = face >> 1;\n"
    "  uint k = CORNERS[gl_VertexID];\n"
    /* The corners go round counter-clockwise seen from the positive side of the axis; a negative
       face is seen from the other side, so its triangles go round the other way. */
    "  if ((face & 1u) == 0u && (k & 1u) == 1u) {\n"
    "    k = 4u - k;\n"
    "  }\n"
    "  uvec3 corner = uvec3(shape & 31u, shape >> 5 & 31u, shape >> 10 & 31u);\n"
    "  corner[(axis + 1u) % 3u] += (k == 1u || k == 2u) ? (shape >> 18 & 15u) + 1u : 0u;\n"
    "  corner[(axis + 2u) % 3u] += k >= 2u ? (shape >> 22 & 15u) + 1u : 0u;\n"
    "  v_seen = vec3(header.xyz - eye_chunk.xyz) * CHUNK_METRES + vec3(corner) * VOXEL_METRES - eye_offset.xyz;\n"
    "  uint lit = light >> (8u * k);\n"
    "  v_light = vec3(float(lit >> 4 & 15u), float(lit & 15u), float(look >> (16u + 2u * k) & 3u));\n"
    "  v_block = look & 0xffffu | (look >> 24) << 16;\n"
    "  v_face = face;\n"
    "  gl_Position = view_proj * vec4(v_seen, 1.0);\n"
    "}\n";

/* The light level is interpolated, unrounded, between corners each at least as bright as the voxel
   in front of them, so the level a face is shaded from is never below the sim's
   (D-DN5S2O3ILYK6OQWP). Sky light is drawn at its level scaled by the sky's and no lower than the
   sky's floor where any reaches (SKY_GLSL's `sky_lit`), in the sky light's hue,
   block light at its own in white, and the picture takes the brighter channel by channel: under
   white sky light that is the brighter level's, and a light colour of full value never darkens the
   level. The light stays one brightness, of the brighter level, and its hue is laid on the encoded
   colour last: encoding is a power, so it scales a product factor by factor. Where block light is
   at least the sky's level the hue is white and nothing is laid on; where there is none, as nearly
   everywhere outdoors, it is the sky light's, as given; only between the two is it the brighter of
   the sky light's and the block light's share of the brightness, per channel. A vector light
   carried through the stage cost terrain about 0.5 ms at p99 on the reference machine (task/day,
   measured); this draws the same picture without it. Occlusion and the face's share then scale the
   brightness by content's factors, which shade the face without changing the level; the light and
   its hue are laid on by `lit_surface` and `lit_hue`, whose light factor the light check reads
   (light_check.h). A place of no light is black, and fog leaves it black (SKY_GLSL's `fade`). Block
   colours are given in linear terms, converted once (`light_of`); the target is sRGB.

   Each carried light whose grid meets the view is a source of its own, at its level and in its
   colour (slice/night DESIGN part 3, "The picture"). A face of every voxel lights each corner of
   its square from the brightest of the grid's four voxels in front around that corner, as the mesh
   lights its corners, and blends the four corners across the square (task/night-tune DESIGN): every
   corner holds the voxel in front, so the face is never below the sim there, and the light is
   continuous from square to square, fading out across the voxel past the last one lit. That costs
   nine reads of a light's grid. A coarse face takes the brighter of the cells pooled at its step
   that it and the voxels in front of it lie in, which hold every voxel its mesh lit it from. A
   point on the edge between two squares of a face, as where a floor meets a wall, takes the voxels
   in front of both: on a face of every voxel through the corners the squares share, on a coarse one
   by reading both, so rounding never lights it from the wrong one alone.
   A light is passed over without a read where the face lies farther from its grid's centre voxel,
   counted along the axes, than its farthest lit voxel does by more than the reads reach. The rules
   are copied in core/src/world/mesh.rs's tests, which hold them to this source line by line and
   the picture to the sim. Where a carried light reaches, the hue is gathered over every source
   (`carried_tint`); by day under white sky light that leaves the picture as it was wherever the
   carried light is dimmer than the sky, and adds it where it is brighter. The world voxel is
   rebuilt from `v_seen` and the camera's offset, and the quad's step rides in `v_block`'s high bits,
   so no varying is added. */
static const char *const TERRAIN_FS_HEAD =
    "#version 430\n"
    "const uint KINDS = " GLSL_VALUE(MORK_BLOCK_KINDS) "u;\n"
    /* An open corner's occlusion: the most its two bits hold. */
    "const float OPEN = 3.0;\n"
    "const float VOXEL_METRES = float(" GLSL_VALUE(MORK_CHUNK_EDGE_METRES) ") / float(" GLSL_VALUE(
        MORK_CHUNK_EDGE_VOXELS) ");\n"
    /* The outward normal of a face of `face`: its axis, then its side. */
    "vec3 normal_of(uint face) {\n"
    "  vec3 normal = vec3(0.0);\n"
    "  normal[face >> 1] = (face & 1u) == 1u ? 1.0 : -1.0;\n"
    "  return normal;\n"
    "}\n"
    SKY_GLSL;
static const char *const TERRAIN_FS =
    "uniform vec4 fog;\n"
    "uniform vec4 curve;\n"
    "uniform vec4 faces[2];\n"
    "uniform vec4 colours[KINDS];\n"
    "in vec3 v_light;\n"
    "in vec3 v_seen;\n"
    "flat in uint v_block;\n"
    "flat in uint v_face;\n"
    "layout(location = 0) out vec4 frag;\n"
    /* The carried lights' brightest level at the face, their colours gathered into `tint` and `most`. */
    "float carried_light(inout vec3 tint, inout float most) {\n"
    "  uint axis = v_face >> 1;\n"
    "  uint ua = (axis + 1u) % 3u, va = (axis + 2u) % 3u;\n"
    /* Half a voxel out of the face, and the face's normal. */
    "  vec3 out_of = vec3(0.0);\n"
    "  out_of[axis] = (v_face & 1u) == 1u ? 0.5 : -0.5;\n"
    "  ivec3 normal = ivec3(sign(out_of));\n"
    "  vec3 p = v_seen / VOXEL_METRES + carried_eye.xyz;\n"
    /* The voxel in front, from either side of the point along the face: a point on the edge between two
       squares, as where a floor meets a wall, takes both, so it is never lit from the wrong one alone. */
    "  vec3 nudge = vec3(1.0 / 256.0);\n"
    "  nudge[axis] = 0.0;\n"
    "  ivec3 front = ivec3(floor(p + out_of - nudge));\n"
    "  ivec3 beyond = ivec3(floor(p + out_of + nudge));\n"
    "  int coarse = int(v_block >> 16);\n"
    "  int edge = 1 << coarse;\n"
    /* The voxel in front of the face's square the point is in, and how far across the square it is:
       a square of every voxel blends its four corners from the nine voxels in front around it. */
    "  vec3 r = p + out_of;\n"
    "  ivec3 square = ivec3(floor(r));\n"
    "  float gu = r[ua] - float(square[ua]), gv = r[va] - float(square[va]);\n"
    "  ivec3 du = ivec3(0), dv = ivec3(0);\n"
    "  du[ua] = 1;\n"
    "  dv[va] = 1;\n"
    /* The voxels a face reads lie within three cell edges of the voxel in front along the axes
       together, and the middle of that voxel within two voxels of the point. */
    "  float margin = float(3 * edge) + 2.5;\n"
    "  float brightest = 0.0, run = 0.0;\n"
    /* The light's index, the same in every fragment, so a light's uniforms are read once for many;
       a run's end is the light before it of another colour, gathered at nothing where nothing lit. */
    "  for (int i = 0; i < carried_count.x; i++) {\n"
    "    if (i > 0 && carried_colour[i] != carried_colour[i - 1]) {\n"
    "      carried_tint(tint, most, curve, run, carried_colour[i - 1].rgb);\n"
    "      run = 0.0;\n"
    "    }\n"
    "    vec3 off = abs(p - carried_reach[i].xyz);\n"
    "    if (off.x + off.y + off.z > carried_reach[i].w + margin) {\n"
    "      continue;\n"
    "    }\n"
    "    ivec3 corner = carried_at[i].xyz;\n"
    "    float level;\n"
    "    if (coarse == 0) {\n"
    "      ivec3 b = square - corner - du - dv;\n"
    "      float m[9];\n"
    "      for (int k = 0; k < 9; k++) {\n"
    "        m[k] = carried_cell(i, 0, b + (k % 3) * du + (k / 3) * dv);\n"
    "      }\n"
    "      float c00 = max(max(m[0], m[1]), max(m[3], m[4])), c10 = max(max(m[1], m[2]), max(m[4], m[5]));\n"
    "      float c01 = max(max(m[3], m[4]), max(m[6], m[7])), c11 = max(max(m[4], m[5]), max(m[7], m[8]));\n"
    "      level = mix(mix(c00, c10, gu), mix(c01, c11, gu), gv);\n"
    "    } else {\n"
    /* The cells pooled at the face's step that hold the voxels in front, and those behind them. */
    "      ivec3 first = corner >> coarse;\n"
    "      ivec3 cell = (front >> coarse) - first;\n"
    "      ivec3 across = (beyond >> coarse) - first;\n"
    "      ivec3 behind = ((front - normal) >> coarse) - first - cell;\n"
    "      level = max(carried_cell(i, coarse, cell), carried_cell(i, coarse, cell + behind));\n"
    "      if (cell != across) {\n"
    "        ivec3 cell_u = cell, cell_v = cell;\n"
    "        cell_u[ua] = across[ua];\n"
    "        cell_v[va] = across[va];\n"
    "        level = max(level, max(carried_cell(i, coarse, cell_u), carried_cell(i, coarse, cell_u + behind)));\n"
    "        level = max(level, max(carried_cell(i, coarse, cell_v), carried_cell(i, coarse, cell_v + behind)));\n"
    "        level = max(level, max(carried_cell(i, coarse, across), carried_cell(i, coarse, across + behind)));\n"
    "      }\n"
    "    }\n"
    "    run = max(run, level);\n"
    "    brightest = max(brightest, level);\n"
    "  }\n"
    "  carried_tint(tint, most, curve, run, carried_colour[carried_count.x - 1].rgb);\n"
    "  return brightest;\n"
    "}\n"
    "void main() {\n"
    "  float sky_level = sky_lit(v_light.x);\n"
    "  vec3 tint = vec3(0.0);\n"
    "  float most = 0.0;\n"
    "  float carried = carried_count.x > 0 ? carried_light(tint, most) : 0.0;\n"
    "  if (beam_count.x > 0) {\n"
    "    carried = max(carried, beam_light(v_seen / VOXEL_METRES + carried_eye.xyz, normal_of(v_face), curve, tint, most));\n"
    "  }\n"
    "  float level = max(max(sky_level, v_light.y), carried);\n"
    "  float bright = brightness(curve, level);\n"
    "  float open = mix(curve.y, 1.0, v_light.z / OPEN);\n"
    "  float face = faces[v_face >> 2][v_face & 3u];\n"
    "  vec3 albedo = colours[min(v_block & 0xffffu, KINDS - 1u)].rgb;\n"
    "  vec3 lit = lit_surface(albedo, bright, open, face);\n"
    "  if (carried > 0.0) {\n"
    "    carried_tint(tint, most, curve, sky_level, sky_light.rgb);\n"
    "    carried_tint(tint, most, curve, v_light.y, vec3(1.0));\n"
    "    lit = lit_hue(lit, tint / most);\n"
    "  } else if (v_light.y < sky_level) {\n"
    "    vec3 hue = sky_light.rgb;\n"
    "    if (v_light.y > 0.0) {\n"
    "      hue = max(hue, vec3(pow(brightness(curve, v_light.y) / bright, 1.0 / GAMMA)));\n"
    "    }\n"
    "    lit = lit_hue(lit, hue);\n"
    "  }\n"
    "  float fogged = clamp((length(v_seen) - fog.x) / (fog.y - fog.x), 0.0, 1.0);\n"
    "  frag = vec4(fade(curve, lit_checked(lit, v_seen), level, v_light.x, fogged), 1.0);\n"
    "}\n";

/* The vertex stage's uniforms: the camera, its chunk apart from its offset in it. */
typedef struct TerrainPlacement {
    float view_proj[16];
    int32_t eye_chunk[4];
    float eye_offset[4];
} TerrainPlacement;

/* Room for the fragment stage's source, joined at init (`carried_shader`). */
constexpr size_t TERRAIN_FS_CAPACITY = 16384;

static sg_pipeline make_pipeline(LightCheckShading check)
{
    static char head[TERRAIN_FS_CAPACITY];
    static char fragment[TERRAIN_FS_CAPACITY];
    static char after[TERRAIN_FS_CAPACITY];
    const char *checked = light_check_head(head, sizeof head, TERRAIN_FS_HEAD, check);
    const char *beamed = beams_shader(after, sizeof after, TERRAIN_FS);
    const char *source =
        checked == nullptr || beamed == nullptr ? nullptr : carried_shader(fragment, sizeof fragment, checked, beamed);
    if (source == nullptr) {
        return (sg_pipeline){};
    }
    sg_shader shader = sg_make_shader(&(sg_shader_desc){
        .vertex_func.source = TERRAIN_VS,
        .fragment_func.source = source,
        .uniform_blocks[0] = {
            .stage = SG_SHADERSTAGE_VERTEX,
            .size = sizeof(TerrainPlacement),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_MAT4, .glsl_name = "view_proj" },
                [1] = { .type = SG_UNIFORMTYPE_INT4, .glsl_name = "eye_chunk" },
                [2] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "eye_offset" },
            },
        },
        .uniform_blocks[1] = {
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .size = sizeof(TerrainLight),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "fog" },
                [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "curve" },
                [2] = { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = 2, .glsl_name = "faces" },
                [3] = { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = MORK_BLOCK_KINDS, .glsl_name = "colours" },
            },
        },
        .uniform_blocks[2] = {
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .size = sizeof(SkyUniforms),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "sky" },
                [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "sky_light" },
            },
        },
        .uniform_blocks[3] = {
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .size = sizeof(CarriedUniforms),
            .glsl_uniforms = { CARRIED_UNIFORMS(0) },
        },
        .uniform_blocks[4] = {
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .size = sizeof(BeamUniforms),
            .glsl_uniforms = { BEAM_UNIFORMS },
        },
        .views = {
            [0].storage_buffer = { .stage = SG_SHADERSTAGE_VERTEX, .readonly = true, .glsl_binding_n = 0 },
            [1].storage_buffer = { .stage = SG_SHADERSTAGE_VERTEX, .readonly = true, .glsl_binding_n = 1 },
            [2].storage_buffer = { .stage = SG_SHADERSTAGE_VERTEX, .readonly = true, .glsl_binding_n = 2 },
            [3].storage_buffer = {
                .stage = SG_SHADERSTAGE_FRAGMENT, .readonly = true, .glsl_binding_n = CARRIED_BINDING,
            },
            [4].storage_buffer = {
                .stage = SG_SHADERSTAGE_FRAGMENT, .readonly = true, .glsl_binding_n = BEAMS_BINDING,
            },
        },
        .label = "terrain shader",
    });
    /* Strictly nearer: drawn after the actors, the terrain leaves them in front where the two lie at
       one depth, and its own faces never overlap at one. */
    return sg_make_pipeline(&(sg_pipeline_desc){
        .shader = shader,
        .color_count = check.on ? 2 : 1,
        .colors = { [0].pixel_format = WORLD_COLOUR_FORMAT, [1].pixel_format = LIGHT_CHECK_FORMAT },
        .depth = { .pixel_format = WORLD_DEPTH_FORMAT, .compare = SG_COMPAREFUNC_LESS, .write_enabled = true },
        .sample_count = 1,
        .primitive_type = SG_PRIMITIVETYPE_TRIANGLE_STRIP,
        .cull_mode = SG_CULLMODE_BACK,
        .face_winding = SG_FACEWINDING_CCW,
        .label = "terrain pipeline",
    });
}

/* A buffer the draw reads, filled by copies alone. */
static sg_buffer make_storage(size_t bytes, const char *label)
{
    return sg_make_buffer(&(sg_buffer_desc){
        .usage = { .storage_buffer = true, .copy_dst = true },
        .size = bytes,
        .label = label,
    });
}

/* A buffer the frame's changes are written to before they are copied to their storage buffer. */
static sg_buffer make_staging(size_t bytes, const char *label)
{
    return sg_make_buffer(&(sg_buffer_desc){
        .usage = { .staging_buffer = true, .write_transient = true, .copy_src = true },
        .size = bytes,
        .label = label,
    });
}

static TerrainLight light_of(const MorkViewSettings *view, const MorkContent *content)
{
    TerrainLight light = {
        .fog = { view->fog_start_m, view->fog_end_m },
        .curve = light_curve(view, view->light_occluded),
    };
    memcpy(light.faces, view->light_faces, sizeof view->light_faces);
    /* In linear terms, once, as the fragment stage lights them. */
    for (size_t kind = 0; kind < MORK_BLOCK_KINDS; kind++) {
        for (size_t channel = 0; channel < 3; channel++) {
            light.colours[kind][channel] = linear(content->block_colours[kind][channel]);
        }
        light.colours[kind][3] = content->block_colours[kind][3];
    }
    return light;
}

void terrain_recolour(TerrainRenderer *renderer, const MorkViewSettings *view, const MorkContent *content)
{
    renderer->light = light_of(view, content);
}

bool terrain_supported(void)
{
    return sg_query_backend() == SG_BACKEND_GLCORE && sg_query_features().compute;
}

bool terrain_init(TerrainRenderer *renderer, uint32_t page_count, const MorkViewSettings *view,
                  const MorkContent *content, LightCheckShading check)
{
    memset(renderer, 0, sizeof *renderer);
    renderer->page_count = page_count;
    renderer->light = light_of(view, content);
    size_t quad_bytes = (size_t)page_count * PAGE_BYTES;
    uint64_t limit = storage_block_limit();
    if (quad_bytes > limit) {
        fprintf(stderr, "terrain: the GPU reads storage buffers of at most %llu bytes, short of the %zu of %u pages\n",
                (unsigned long long)limit, quad_bytes, (unsigned)page_count);
        return false;
    }
    size_t list_bytes = (size_t)page_count * sizeof(uint32_t);
    size_t drawn_bytes = list_bytes * PAGE_RUNS;
    renderer->changed = malloc(list_bytes);
    renderer->drawn_runs = malloc(drawn_bytes);
    renderer->live_pages = malloc(list_bytes);
    renderer->seen_pages = malloc((size_t)page_count * sizeof *renderer->seen_pages);
    renderer->seen_order = malloc(list_bytes);
    size_t header_bytes = (size_t)page_count * HEADER_BYTES;
    renderer->page_headers = malloc(header_bytes);
    if (renderer->changed == nullptr || renderer->drawn_runs == nullptr || renderer->live_pages == nullptr
        || renderer->seen_pages == nullptr || renderer->seen_order == nullptr || renderer->page_headers == nullptr) {
        fprintf(stderr, "terrain: no memory for the lists of pages and their headers\n");
        return false;
    }
    renderer->quads = make_storage(quad_bytes, "terrain quads");
    renderer->headers = make_storage(header_bytes, "terrain page headers");
    renderer->drawn = make_storage(drawn_bytes, "terrain drawn runs");
    renderer->quads_staging = make_staging(quad_bytes, "terrain quads staging");
    renderer->headers_staging = make_staging(header_bytes, "terrain page headers staging");
    renderer->drawn_staging = make_staging(drawn_bytes, "terrain drawn runs staging");
    renderer->quads_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = renderer->quads });
    renderer->headers_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = renderer->headers });
    renderer->drawn_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = renderer->drawn });
    renderer->pipeline = make_pipeline(check);
    const sg_buffer buffers[] = { renderer->quads,         renderer->headers,         renderer->drawn,
                                  renderer->quads_staging, renderer->headers_staging, renderer->drawn_staging };
    for (size_t i = 0; i < sizeof buffers / sizeof *buffers; i++) {
        if (sg_query_buffer_state(buffers[i]) != SG_RESOURCESTATE_VALID) {
            fprintf(stderr, "terrain: the GPU refused a buffer for %u pages\n", (unsigned)page_count);
            return false;
        }
    }
    if (sg_query_pipeline_state(renderer->pipeline) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "terrain: the GPU refused the pipeline\n");
        return false;
    }
    return true;
}

void terrain_shutdown(TerrainRenderer *renderer)
{
    /* sg_shutdown releases every GPU resource; nothing outlives it. */
    free(renderer->changed);
    free(renderer->drawn_runs);
    free(renderer->live_pages);
    free(renderer->seen_pages);
    free(renderer->seen_order);
    free(renderer->page_headers);
    memset(renderer, 0, sizeof *renderer);
}

static int compare_pages(const void *a, const void *b)
{
    uint32_t x = *(const uint32_t *)a, y = *(const uint32_t *)b;
    return (x > y) - (x < y);
}

/* The end of the run of consecutive pages that starts at `changed[first]`. */
static uint32_t run_end(const uint32_t *changed, uint32_t count, uint32_t first)
{
    uint32_t end = first + 1;
    while (end < count && changed[end] == changed[end - 1] + 1) {
        end++;
    }
    return end;
}

static void write_staging(sg_buffer staging, const void *region, size_t offset, size_t bytes)
{
    sg_write_buffer_transient(&(sg_write_buffer_desc){
        .src = { .data = { (const uint8_t *)region + offset, bytes } },
        .dst = { .buffer = staging, .offset = offset },
        .size = bytes,
    });
}

static void copy_staged(sg_buffer staging, sg_buffer storage, size_t offset, size_t bytes)
{
    sg_copy_buffer_to_buffer(&(sg_copy_buffer_to_buffer_desc){
        .src = { .buffer = staging, .offset = offset },
        .dst = { .buffer = storage, .offset = offset },
        .size = bytes,
    });
}

/* The facings, as bits by face, of the faces in a box from `low` to `high` around the eye that may
   point at it: a face is seen only from in front of it, and the box holds every face's plane. */
static uint32_t facing_eye(const float low[3], const float high[3])
{
    uint32_t facings = 0;
    for (int axis = 0; axis < 3; axis++) {
        facings |= (high[axis] >= 0 ? 1u : 0u) << (2 * axis);
        facings |= (low[axis] <= 0 ? 1u : 0u) << (2 * axis + 1);
    }
    return facings;
}

/* Lists in `renderer->drawn_runs` the runs of the live pages whose chunk `camera` may see and that
   hold a face that may point at it, nearest ring of chunks first, so that the depth test hides a
   face behind a nearer one before its fragments are shaded; returns how many. A count of each ring
   orders them in two passes, which a comparison sort of thousands of pages each frame would not. */
static uint32_t list_seen(TerrainRenderer *renderer, const Camera *camera, float aspect)
{
    Frustum frustum;
    camera_frustum(camera, aspect, &frustum);
    /* How many pages lie in the rings nearer than each, then where the next of each ring goes. */
    uint32_t starts[TERRAIN_RINGS + 1] = { 0 };
    uint32_t seen = 0;
    for (uint32_t at = 0; at < renderer->live_count; at++) {
        uint32_t page = renderer->live_pages[at];
        const int32_t *header = &renderer->page_headers[(size_t)page * HEADER_INTS];
        float low[3], high[3];
        uint32_t ring = 0;
        for (int axis = 0; axis < 3; axis++) {
            int32_t chunks = header[axis] - camera->eye.chunk[axis];
            low[axis] = (float)chunks * (float)MORK_CHUNK_EDGE_METRES - camera->eye.offset[axis];
            high[axis] = low[axis] + (float)MORK_CHUNK_EDGE_METRES;
            uint32_t across = (uint32_t)(chunks < 0 ? -chunks : chunks);
            ring = across > ring ? across : ring;
        }
        if (!frustum_may_see(&frustum, low, high)) {
            continue;
        }
        /* The last ring catches every page past it (TERRAIN_RINGS). */
        ring = ring < TERRAIN_RINGS ? ring : TERRAIN_RINGS - 1;
        starts[ring + 1]++;
        renderer->seen_pages[seen++] =
            (TerrainSeenPage){ .page = page, .ring = ring, .facing = facing_eye(low, high) };
    }
    for (uint32_t ring = 0; ring < TERRAIN_RINGS; ring++) {
        starts[ring + 1] += starts[ring];
    }
    for (uint32_t at = 0; at < seen; at++) {
        renderer->seen_order[starts[renderer->seen_pages[at].ring]++] = at;
    }
    uint32_t count = 0;
    for (uint32_t at = 0; at < seen; at++) {
        const TerrainSeenPage *seen_page = &renderer->seen_pages[renderer->seen_order[at]];
        uint32_t page = seen_page->page, facing = seen_page->facing;
        const int32_t *header = &renderer->page_headers[(size_t)page * HEADER_INTS];
        uint32_t facings = (uint32_t)header[3] >> MORK_PAGE_COUNT_BITS;
        for (uint32_t run = 0; run < PAGE_RUNS; run++) {
            if ((facings >> (run * MORK_FACES) & FACINGS_MASK & facing) != 0) {
                renderer->drawn_runs[count++] = page * PAGE_RUNS + run;
            }
        }
    }
    return count;
}

bool terrain_upload(TerrainRenderer *renderer, MorkCore *core)
{
    MorkTerrain terrain = {};
    MorkResult got = mork_core_terrain(core, &terrain);
    if (got != MorkResult_Ok || terrain.page_count != renderer->page_count) {
        fprintf(stderr, "terrain: the core gave an error for its pages (result %u) or holds %u, not %u\n",
                (unsigned)got, (unsigned)terrain.page_count, (unsigned)renderer->page_count);
        return false;
    }
    /* The lists name each page at most once; more would overrun what was sized for them. */
    if (terrain.dirty_count > renderer->page_count || terrain.live_count > renderer->page_count) {
        fprintf(stderr, "terrain: the core lists %u changed and %u live pages, past its %u\n",
                (unsigned)terrain.dirty_count, (unsigned)terrain.live_count, (unsigned)renderer->page_count);
        return false;
    }
    uint32_t count = terrain.dirty_count;
    if (count > 0) {
        memcpy(renderer->changed, terrain.dirty, (size_t)count * sizeof *renderer->changed);
        qsort(renderer->changed, count, sizeof *renderer->changed, compare_pages);
    }
    /* Every write to a staging buffer comes before its first copy in the frame. */
    for (uint32_t first = 0, end = 0; first < count; first = end) {
        end = run_end(renderer->changed, count, first);
        uint32_t page = renderer->changed[first], pages = end - first;
        write_staging(renderer->quads_staging, terrain.pages, page * PAGE_BYTES, pages * PAGE_BYTES);
        write_staging(renderer->headers_staging, terrain.page_headers, page * HEADER_BYTES, pages * HEADER_BYTES);
        /* Kept for culling, which goes on once the session, and its pages, are gone. */
        memcpy(&renderer->page_headers[(size_t)page * HEADER_INTS], &terrain.page_headers[(size_t)page * HEADER_INTS],
               pages * HEADER_BYTES);
    }
    for (uint32_t first = 0, end = 0; first < count; first = end) {
        end = run_end(renderer->changed, count, first);
        uint32_t page = renderer->changed[first], pages = end - first;
        copy_staged(renderer->quads_staging, renderer->quads, page * PAGE_BYTES, pages * PAGE_BYTES);
        copy_staged(renderer->headers_staging, renderer->headers, page * HEADER_BYTES, pages * HEADER_BYTES);
    }
    renderer->live_count = terrain.live_count;
    if (terrain.live_count > 0) {
        memcpy(renderer->live_pages, terrain.live, (size_t)terrain.live_count * sizeof *renderer->live_pages);
    }
    MorkResult taken = mork_core_terrain_taken(core);
    if (taken != MorkResult_Ok) {
        fprintf(stderr, "terrain: the core gave an error for the pages' taking (result %u)\n", (unsigned)taken);
        return false;
    }
    return true;
}

void terrain_cull(TerrainRenderer *renderer, const Camera *camera, float aspect)
{
    renderer->drawn_count = list_seen(renderer, camera, aspect);
    renderer->culled_for = *camera;
    renderer->culled_aspect = aspect;
    size_t drawn_bytes = (size_t)renderer->drawn_count * sizeof(uint32_t);
    if (drawn_bytes > 0) {
        write_staging(renderer->drawn_staging, renderer->drawn_runs, 0, drawn_bytes);
        copy_staged(renderer->drawn_staging, renderer->drawn, 0, drawn_bytes);
    }
}

bool terrain_culled_for(const TerrainRenderer *renderer, const Camera *camera, float aspect)
{
    return camera_same(&renderer->culled_for, camera) && renderer->culled_aspect == aspect;
}

void terrain_draw(const TerrainRenderer *renderer, const Camera *camera, float aspect, const SkyUniforms *sky,
                  const CarriedLights *carried, const CarriedUniforms *seen, const BeamLights *beams,
                  const BeamUniforms *beamed)
{
    if (renderer->drawn_count == 0) {
        return;
    }
    TerrainPlacement placement = {
        .eye_chunk = { camera->eye.chunk[0], camera->eye.chunk[1], camera->eye.chunk[2] },
        .eye_offset = { camera->eye.offset[0], camera->eye.offset[1], camera->eye.offset[2] },
    };
    camera_view_projection(camera, aspect, placement.view_proj);
    sg_apply_pipeline(renderer->pipeline);
    sg_apply_bindings(&(sg_bindings){
        .views = { renderer->quads_view, renderer->headers_view, renderer->drawn_view, carried->grids_view,
                   beams->boxes_view },
    });
    sg_apply_uniforms(0, &SG_RANGE(placement));
    sg_apply_uniforms(1, &SG_RANGE(renderer->light));
    sg_apply_uniforms(2, &(sg_range){ sky, sizeof *sky });
    sg_apply_uniforms(3, &(sg_range){ seen, sizeof *seen });
    sg_apply_uniforms(4, &(sg_range){ beamed, sizeof *beamed });
    sg_draw(0, QUAD_VERTICES, (int)(renderer->drawn_count * MORK_RUN_QUADS));
}
