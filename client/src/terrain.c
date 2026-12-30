#include "terrain.h"

#include "crack_pattern.h"

#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "gl.h"
#include "gl_needs.h"
#include "gpu_errors.h"
#include "shader_discards.h"
#include "world_target.h"

/* The largest storage buffer a shader may read: GL guarantees only 16 MiB, short of a view distance's pages. */
static uint64_t storage_block_limit(void)
{
    GLint64 most = 0;
    glGetInteger64v(GL_MAX_SHADER_STORAGE_BLOCK_SIZE, &most);
    return most > 0 ? (uint64_t)most : 0;
}

static bool clear_gpu_errors(void)
{
    return gpu_errors_clear(gpu_next_error);
}

/* Under GL, sokol calls every buffer valid whatever the driver did with its allocation, so the error it
   left is read here. */
static bool gpu_ran_out(void)
{
    return gpu_errors_failed(gpu_next_error);
}

/* The grids of cracks, after the carried lights' and the beams'. */
#define CRACKS_BINDING 5
/* Where the crack shader takes its grids and its uniforms among a pipeline's. */
constexpr int CRACKS_VIEW = 5;
constexpr int CRACK_FACES_VIEW = 6;
constexpr int CRACKS_UNIFORMS = 5;
/* Where a pipeline takes its colours: the blocks', or the trim's. */
constexpr int PAINT_UNIFORMS = 6;
/* Where it takes what the trial's shade is worked out of, in both stages (daylight.h). */
constexpr int SHADE_BLOCK = 7;
static_assert(CARRIED_BINDING < GL_NEEDS_BINDINGS && BEAMS_BINDING < GL_NEEDS_BINDINGS
                  && CRACKS_BINDING < GL_NEEDS_BINDINGS,
              "gl_needs.h asks for every storage binding the shaders name");
constexpr size_t PAGE_BYTES = (size_t)MORK_PAGE_QUADS * MORK_QUAD_WORDS * sizeof(uint32_t);
constexpr size_t HEADER_BYTES = TERRAIN_HEADER_INTS * sizeof(int32_t);
/* A page's runs in one of the five lists drawn. */
constexpr size_t LISTED_BYTES = TERRAIN_PAGE_RUNS * sizeof(uint32_t);
/* A page on the GPU: in its storage buffers, and in their staging buffers, which sokol gives a slot for each
   frame in flight. */
constexpr size_t GPU_PAGE_BYTES = (PAGE_BYTES + HEADER_BYTES + 5 * LISTED_BYTES) * (1 + SG_NUM_INFLIGHT_FRAMES);
constexpr size_t GRID_BYTES = MORK_CRACK_GRID_WORDS * sizeof(uint32_t);
constexpr size_t GRIDS_BYTES = MORK_CRACK_GRIDS * GRID_BYTES;
/* The grids of cracks, which every session holds alike, and their staging, and the cracks' lines. */
constexpr size_t GPU_GRIDS_BYTES = GRIDS_BYTES * (1 + SG_NUM_INFLIGHT_FRAMES) + CRACK_PATTERN_BYTES;
static_assert((uint64_t)MORK_MAX_MESH_PAGES * GPU_PAGE_BYTES + GPU_GRIDS_BYTES <= (uint64_t)1 << 30,
              "the largest store fits the GPU budget of 1 GiB (D-CBCY4M2MH23FPM7A)");
/* A quad is an instance of a strip of two triangles: the instance names the quad and the vertex its
   corner, so the vertex stage runs once a corner. What terrain costs the GPU is how often that
   stage runs (L-GD2FKL5WRNUN7H5R). */
constexpr int QUAD_VERTICES = 4;
constexpr int TRIM_VERTICES = 3;
static_assert(MORK_CHUNK_EDGE_VOXELS % 2 == 0, "the ladders' cut tells a voxel by its parity across chunks");
static_assert(MORK_BLOCK_KINDS <= 64 && MORK_CRACK_GRIDS <= (1 << 8),
              "v_block holds a 6-bit block kind beside tone, dirt and an 8-bit crack grid");

/* The header's constants, spelled into the shaders' source. */
#define GLSL_TEXT(x) #x
#define GLSL_VALUE(x) GLSL_TEXT(x)

/* Content's shade by facing, which both stages read: one uniform of the program, which the fragment
   stage's block uploads. */
#define FACES_GLSL "uniform vec4 faces[2];\n"

/* The stages' sources are one source built five times: for the pages of ladders' faces
   (MORK_PAGE_LADDERS) with LADDERS defined, which draws a panel off its wall and cuts its rails and
   rungs out with a `discard`, and for every other page without, which can never discard. A fragment
   stage that can discard keeps the GPU from writing depth before it shades, for every fragment it
   draws: drawn in one pipeline with the ladders, all terrain cost 11 to 16 % more at p99 on the
   reference machine with no ladder in sight. CRACKS draws the cracks of damaged blocks: for the pages
   of chunks that have any, in place of the plain source and not over it, so that each face is drawn
   once and plain terrain without cracks pays nothing for them; ladders always define CRACKS (reading
   the empty grid when uncracked), rather than adding a pipeline to save a read on few pixels. TRIM
   draws buildings' trim (MORK_PAGE_TRIM): an instance is one triangle, whose own direction shades it
   and which the light carried and beamed meets by. With CRACKS beside it, it draws the trim of the
   chunks that have any, so that all other trim pays nothing for them either.
   Each source follows its version line (`versioned`). */
static const char *const TERRAIN_VS =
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
    /* A quad's bit (core/src/world/mesh.rs) that says its field holds a slope's rises, which set the
       bits that hold a level and a ladder's elsewhere. */
    "const uint SLOPED = 1u << 31u;\n"
    /* Marks an ordinary fine quad whose corners carry packed 3-bit slides along its face plane. */
    "const uint SLID_BIT = 1u << 27u;\n"
    "const float SLIDE_STEP = float(" GLSL_VALUE(MORK_MAX_SLIDE_MM) ") / (3000.0 * VOXEL_METRES);\n"
    "#ifndef LADDERS\n"
    "vec3 corner_slide(uint look, uint k, uint axis) {\n"
    "  int code = int(look >> (3u + 6u * k));\n"
    "  vec3 shift = vec3(0.0, float(bitfieldExtract(code, 0, 3)), float(bitfieldExtract(code, 3, 3))) * SLIDE_STEP;\n"
    "  return axis == 0u ? shift : axis == 1u ? shift.zxy : shift.yzx;\n"
    "}\n"
    "#endif\n"
    /* The bits of one corner's rise, and every corner's rise at a whole voxel, 64 of its 64ths. */
    "const uint RISE_BITS = 127u;\n"
    "const float RISE_ONE = 64.0;\n"
    "const uint WHOLE_RISES = 64u | 64u << 7u | 64u << 14u | 64u << 21u;\n"
    /* The bit of `v_block` that says the triangle is inside its voxel, as the fragment stage takes
       it; above it that voxel's parity along x, y and z. */
    "const uint INTERIOR = 1u << 28u;\n"
    "#ifdef LADDERS\n"
    /* A ladder's face's bit of the field that says its rungs lie along z, not x. */
    "const uint RUNGS_ALONG_Z_BIT = 1u << 3u;\n"
    /* And those that say a ladder adjoins it across, on either side. */
    "const uint JOINED_BITS = 3u << 4u;\n"
    /* How far a ladder's panel is drawn off its wall, in voxels: a ladder's rails stand off a wall, and
       the panel and the wall's face never meet at one depth. */
    "const float PANEL_GAP = 1.0 / 16.0;\n"
    "#endif\n"
    /* Where a drawn run's grid of cracks stands above it. */
    "const uint GRID_SHIFT = 20u;\n"
    "#ifdef CRACKS\n"
    /* The point a face looks its crack up at, in voxels from its chunk's corner, moved on by the
       chunk's place among four along each axis so that the pattern differs between neighbours: `corner`
       as it lies before any shift, pulled toward the middle of the quad's own voxel, so that between
       such points every pixel lies strictly inside that voxel and rounding cannot put it in the next
       one. */
    "out vec3 v_crack;\n"
    "vec3 crack_point(vec3 corner, uvec3 voxel) {\n"
    "  return mix(corner, vec3(voxel) + 0.5, 1.0 / 1024.0);\n"
    "}\n"
    /* On a slid face, pulling toward each block's middle would split cracks across a shared slid
       edge; pulling straight inward and clamping inside the chunk keeps both neighbours aligned and
       stops chunk-border cells from wrapping across the grid. */
    "vec3 crack_slid(vec3 place, uint face) {\n"
    "  place[face >> 1] += (face & 1u) == 1u ? -1.0 / 1024.0 : 1.0 / 1024.0;\n"
    "  return clamp(place, vec3(1.0 / 1024.0), vec3(float(" GLSL_VALUE(MORK_CHUNK_EDGE_VOXELS) ") - 1.0 / 1024.0));\n"
    "}\n"
    "#endif\n"
    "layout(std430, binding = 0) readonly buffer Quads { uint quads[]; };\n"
    "layout(std430, binding = 1) readonly buffer Headers { ivec4 headers[]; };\n"
    "layout(std430, binding = 2) readonly buffer Drawn { uint drawn[]; };\n"
    "uniform mat4 view_proj;\n"
    "uniform ivec4 eye_chunk;\n"
    "uniform vec4 eye_offset;\n"
    FACES_GLSL
    "const uint FACE_BITS = 7u;\n"
    /* The corner's sky light, block light and ambient occlusion. */
    "out vec3 v_light;\n"
    /* Relative to the camera, which with the camera's offset in its chunk is the world voxel's place:
       no varying more (L-Q3SNOLQFDSZW5XB5). */
    "out vec3 v_seen;\n"
    /* One place for a corner that two chunks, or two of the programs, each name from their own side: the
       sums are done as written, whose every step but the last is exact, or single pixels of a border show
       the sky (tools/harness/tests/checkout/terrain_corners.rs). */
    "precise v_seen;\n"
    "precise gl_Position;\n"
    /* The block, above it the steps coarser than every voxel the quad was meshed at, and at bit 24 on
       a ladder's RUNGS_ALONG_Z, joined sides and parity, so that no varying is added. */
    "flat out uint v_block;\n"
    "flat out uint v_face;\n";
/* Faceted-ground triangle unpacking (core/src/world/mesh.rs, Quad::facet). Kept in its own
   string literal so every stage literal stays under C's 4095-byte minimum limit. */
static const char *const TERRAIN_VS_FACET =
    "#ifndef LADDERS\n"
    "const uint FACET = 1u << 31u;\n"
    "const uint FACET_SURFACE = 1u << 21u;\n"
    "const uint FACET_CUT = 1u << 27u;\n"
    /* A slope's quad's bit of its fourth word that says it is a slant's (core/src/world/mesh.rs). */
    "const uint SLANT_QUAD = 1u << 30u;\n"
    /* Two bits of a piece's second corner's height, which say it is a slant's slope's. */
    "const uint SLOPE_PIECE = 3u << 16u;\n"
    /* The bits of a slope's word (core/src/world/mesh.rs, slope_word) that say which voxels round it light it,
       which `v_face` takes above the facing. Above them stand the quarter turns it rises toward, from +z by way
       of +x. */
    "const uint REACHED_BITS = 12u;\n"
    "uint reached_face(uint word, uint face) {\n"
    "  return (word & (1u << REACHED_BITS) - 1u) << 3 | face;\n"
    "}\n"
    /* The bits of `v_block` of a slant's slope in `voxel`, `word` its own: an interior's, SLANT and above it the
       turns. */
    "const uint SLANT = 1u << 22u;\n"
    "uint slant_bits(uint word, uvec3 voxel) {\n"
    "  return INTERIOR | SLANT | (word >> REACHED_BITS & 3u) << 23 | ((voxel.x & 1u) | (voxel.y & 1u) << 1 | (voxel.z & 1u) << 2) << 29;\n"
    "}\n"
    /* Tells the fragment stage of a whole slope, if the fourth word says the top is one. */
    "void slant_slope(uint word, uint shape, uint face, inout uint interior) {\n"
    "  if ((word & SLANT_QUAD) != 0u) {\n"
    "    interior = slant_bits(word, uvec3(shape, shape >> 4, shape >> 8));\n"
    "    v_face = reached_face(word, face);\n"
    "  }\n"
    "}\n"
    "void draw_facet(ivec4 header, uint shape, uint look, uint light, uint extra, uint face) {\n"
    "  uint vi = min(uint(gl_VertexID), 2u);\n"
    "  vec3 cell_at = vec3(uvec3(extra >> 27u & 3u, extra >> 29u & 3u, light >> 30u & 3u) * 4u);\n"
    "  vec3 p0 = cell_at + vec3(uvec3(shape, shape >> 9u, shape >> 18u) & 511u) / 64.0;\n"
    "  vec3 p1 = cell_at + vec3(uvec3(look, look >> 9u, look >> 18u) & 511u) / 64.0;\n"
    "  vec3 p2 = cell_at + vec3(uvec3(extra, extra >> 9u, extra >> 18u) & 511u) / 64.0;\n"
    /* A piece of a slant's slope, cut where natural ground crosses its edges, says its slope's word in place of the
       heights of its second and third corner, which lie on the slope through the first. */
    "  bool is_slope = (look & SLOPE_PIECE) == SLOPE_PIECE;\n"
    "  uint word = (look >> 9u & 127u) | (extra >> 9u & 127u) << 7u;\n"
    "  if (is_slope) {\n"
    "    uint turns = word >> REACHED_BITS;\n"
    "    vec2 way = ((turns & 1u) == 1u ? vec2(1.0, 0.0) : vec2(0.0, 1.0)) * (turns < 2u ? 1.0 : -1.0);\n"
    "    p1.y = p0.y + dot(p1.xz - p0.xz, way);\n"
    "    p2.y = p0.y + dot(p2.xz - p0.xz, way);\n"
    "  }\n"
    "  vec3 place = vi == 0u ? p0 : vi == 1u ? p1 : p2;\n"
    "  v_seen = vec3(header.xyz - eye_chunk.xyz) * CHUNK_METRES + place * VOXEL_METRES - eye_offset.xyz;\n"
    "  uint lit = light >> (8u * vi);\n"
    "  v_light = vec3(float(lit >> 4 & 15u), float(lit & 15u), 3.0);\n"
    "  uint block = (shape >> 27u) | ((light >> 24u & 63u) << 5u);\n"
    "  bool is_cut = (look & FACET_CUT) != 0u;\n"
    /* A cut face says so by FACET_SURFACE without INTERIOR: ground may shut the voxel before it (`carried_light`). */
    "  v_block = is_cut ? block | FACET_SURFACE : block;\n"
    "  v_face = face;\n"
    "  vec3 n = cross(p1 - p0, p2 - p0);\n"
    "  vec3 middle = (p0 + p1 + p2) / 3.0;\n"
    "  if (is_slope) {\n"
    "    v_face = reached_face(word, face);\n"
    "    v_block = block | slant_bits(word, uvec3(middle));\n"
    "  } else if (!is_cut) {\n"
    "    float n2 = dot(n, n);\n"
    "#ifdef SHADE\n"
    "    v_face = (n2 > 0.0 ? shade_packed(n / sqrt(n2)) : shade_ready(face)) << 3 | face;\n"
    "#else\n"
    "    vec3 side = vec3(n.x > 0.0 ? faces[0].y : faces[0].x, n.y > 0.0 ? faces[0].w : faces[0].z, n.z > 0.0 ? faces[1].y : faces[1].x);\n"
    "    float share = n2 > 0.0 ? dot(n * n, side) / n2 : faces[face >> 2][face & 3u];\n"
    "    v_face = (floatBitsToUint(share) & ~FACE_BITS) | face;\n"
    "#endif\n"
    "    v_block |= INTERIOR | FACET_SURFACE;\n"
    "  }\n"
    "#ifdef CRACKS\n"
    "  vec3 chunk_off = vec3(header.xyz & 3) * float(" GLSL_VALUE(MORK_CHUNK_EDGE_VOXELS) ");\n"
    "  if (is_cut) {\n"
    "    vec3 normal = vec3(0.0);\n"
    "    normal[face >> 1] = is_slope ? 0.0 : (face & 1u) == 1u ? 1.0 : -1.0;\n"
    "    uvec3 voxel = uvec3(clamp(floor(middle - normal * 0.25), vec3(0.0), vec3(15.0)));\n"
    "    v_crack = crack_point(place, voxel) + chunk_off;\n"
    "  } else {\n"
    "    float nlen = length(n);\n"
    "    vec3 inward = nlen > 0.0 ? n / nlen * (1.0 / 512.0) : vec3(0.0);\n"
    "    v_crack = clamp(place - inward, vec3(1.0 / 1024.0), vec3(float(" GLSL_VALUE(MORK_CHUNK_EDGE_VOXELS) ") - 1.0 / 1024.0)) + chunk_off;\n"
    "  }\n"
    "#endif\n"
    "  gl_Position = view_proj * vec4(v_seen, 1.0);\n"
    "}\n"
    "#endif\n";
/* A piece of a joined face (core/src/world/mesh.rs, Quad::joined): two triangles over four corners of one plane,
   counter-clockwise as they are seen, so that no face is turned here. */
static const char *const TERRAIN_VS_JOINED =
    "#ifndef LADDERS\n"
    "const uint JOINED = 1u << 29u;\n"
    /* The bit of `v_block` of a joined slope: the parity along its course is none, as it goes on over several voxels.
       Where it begins, counted from the eye's chunk and by 32, and how many voxels it spans stand in `v_face` above
       what lights a slope (`held_on_course`). */
    "const uint COURSE = 1u << 25u;\n"
    /* The bits of one of its numbers, and what is added to the height at which a slope that rises with its axis would
       meet the axis's start. */
    "const uint NUMBER = 31u;\n"
    "const uint RISING_OFFSET = 15u;\n"
    "void draw_joined(ivec4 header, uint shape, uint look, uint light, uint extra, uint face) {\n"
    "  uint k = CORNERS[gl_VertexID];\n"
    "  uint pair = (k < 2u ? look : extra) >> 10u * (k & 1u);\n"
    "  uint plane = shape & NUMBER, a = pair & NUMBER, b = pair >> 5 & NUMBER;\n"
    "  uvec3 along = uvec3(plane, a, b);\n"
    "  uvec3 corner = face < 2u ? along : face < 4u ? along.zxy : along.yzx;\n"
    "  v_block = shape >> 12 & 2047u;\n"
    "  v_face = face;\n"
    "  if ((extra & SLANT_QUAD) != 0u) {\n"
    "    uint word = (shape >> 5 & 127u) | (look >> 20 & 127u) << 7;\n"
    "    uint turns = word >> REACHED_BITS;\n"
    "    bool along_x = (turns & 1u) == 1u, rising = turns < 2u;\n"
    "    uint uphill = rising ? b + RISING_OFFSET - plane : plane - b;\n"
    "    corner = along_x ? uvec3(uphill, b, a) : uvec3(a, b, uphill);\n"
    /* The voxels of the course lie at the lowest of its corners. */
    "    uvec4 heights = uvec4(look >> 5, look >> 15, extra >> 5, extra >> 15) & NUMBER;\n"
    "    uint low = min(min(heights.x, heights.y), min(heights.z, heights.w));\n"
    "    uint first = rising ? low + RISING_OFFSET - plane : plane - low - 1u;\n"
    "    v_block |= slant_bits(word, along_x ? uvec3(first, low, 0u) : uvec3(0u, low, first)) | COURSE;\n"
    "    uvec4 ends = uvec4(look, look >> 10, extra, extra >> 10) & NUMBER;\n"
    "    uint from = min(min(ends.x, ends.y), min(ends.z, ends.w)), to = max(max(ends.x, ends.y), max(ends.z, ends.w));\n"
    "    ivec3 chunk = header.xyz - eye_chunk.xyz;\n"
    "    uint start = uint(int(from) + (along_x ? chunk.z : chunk.x) * " GLSL_VALUE(MORK_CHUNK_EDGE_VOXELS) ") & 31u;\n"
    "    v_face = reached_face(word, face) | start << 15 | to - from << 20;\n"
    "  }\n"
    "  vec3 place = vec3(corner);\n"
    "  v_seen = vec3(header.xyz - eye_chunk.xyz) * CHUNK_METRES + place * VOXEL_METRES - eye_offset.xyz;\n"
    "  uint lit = light >> (8u * k);\n"
    /* Open at every corner (`OPEN`). A crack would lie on many voxels: it takes the empty grid, as a coarse face does. */
    "  v_light = vec3(float(lit >> 4 & 15u), float(lit & 15u), 3.0);\n"
    "  gl_Position = view_proj * vec4(v_seen, 1.0);\n"
    "}\n"
    "#endif\n";
/* The vertex stage past its declarations, joined to them at init, each within the longest string C
   promises to take. */
static const char *const TERRAIN_VS_MAIN =
    "void main() {\n"
    "  uint quad = uint(gl_InstanceID);\n"
    "  uint run = drawn[quad / RUN_QUADS];\n"
    "#ifdef CRACKS\n"
    "  uint grid = run >> GRID_SHIFT;\n"
    "  run &= (1u << GRID_SHIFT) - 1u;\n"
    "  v_crack = vec3(0.0);\n"
    "#endif\n"
    "  uint page = run / PAGE_RUNS;\n"
    "  uint slot = run % PAGE_RUNS * RUN_QUADS + quad % RUN_QUADS;\n"
    "  ivec4 header = headers[page];\n"
    "  v_light = vec3(0.0);\n"
    "  v_seen = vec3(0.0);\n"
    "  v_block = 0u;\n"
    "  v_face = 0u;\n"
    /* Past the page's quads, of which the header holds one less than there are: every vertex of the quad lands on one point, so nothing is drawn. */
    "  if (slot > (uint(header.w) & COUNT_MASK)) {\n"
    "    gl_Position = vec4(0.0, 0.0, 0.0, 1.0);\n"
    "    return;\n"
    "  }\n"
    "  uint at = (page * PAGE_QUADS + slot) * QUAD_WORDS;\n"
    "  uint shape = quads[at];\n"
    "  uint look = quads[at + 1u];\n"
    "  uint light = quads[at + 2u];\n"
    "  uint face = look >> 28 & 7u;\n"
    "#ifndef LADDERS\n"
    "  if ((look & SLOPED) != 0u) {\n"
    "    uint extra = quads[at + 3u];\n"
    "    if ((extra & FACET) != 0u) {\n"
    "      draw_facet(header, shape, look, light, extra, face);\n"
    "#ifdef CRACKS\n"
    "      v_block |= (grid & 31u) << 11 | (grid >> 5) << 18;\n"
    "#endif\n"
    "      return;\n"
    "    }\n"
    "    if ((extra & JOINED) != 0u) {\n"
    "      draw_joined(header, shape, look, light, extra, face);\n"
    "      return;\n"
    "    }\n"
    "  }\n"
    "#endif\n"
    "  uint axis = face >> 1;\n"
    "  uint level = look & 3u;\n"
    "  uint k = CORNERS[gl_VertexID];\n"
    /* The corners go round counter-clockwise seen from the positive side of the axis; a negative
       face is seen from the other side, so its triangles go round the other way. */
    "  if ((face & 1u) == 0u && (k & 1u) == 1u) {\n"
    "    k = 4u - k;\n"
    "  }\n"
    /* A slope's quad (core/src/world/mesh.rs), which is never in a ladders' page. What it takes is
       one branch here, its result picked up below by a select: every vertex of all terrain pays for
       what the compiler flattens into the path of an ordinary quad.

       A sloped top's split along the other diagonal, ANTI, turns the corner order by one. The
       strip's two triangles end on different vertices, the third and the fourth, so each has flat
       bits of its own: each is its two corners of the diagonal and one of its own, the first
       vertex's or the fourth's. A triangle whose three rises are all 0 or all 64 lies on the voxel
       lattice and is lit as a face; any other is inside its voxel. All 0 on a chunk's floor, it
       would share its plane with the flat top left under it, so its own corner is laid on the
       diagonal and only the flat top shows.

       An interior is shaded by its triangle's own normal, so that a hillside shows its shape: each
       axis's side by the square of the normal's share along it. The share is one for the triangle
       and lies above the facing in `v_face`. The normal is (-dh/dx, 1, -dh/dz): the rise lost along
       the triangle's edge on each axis, the corners in order at (x, z) (0, 0), (0, 1), (1, 1) and
       (1, 0). From the rises it is exact at a triangle's edge too, where the fragment stage's
       derivatives are not.

       A slant's slope and its cut sides (SLANT_QUAD) are drawn as a top and as risers are, in the slant's own
       voxel. Its slope always rises from 0 to 64, so each of its triangles is an interior. In place of the
       share, which its turns give, `v_face` takes the voxels round it that light it. */
    "  uint interior = 0u;\n"
    "  float height = -1.0;\n"
    "  v_face = face;\n"
    "#ifndef LADDERS\n"
    "  if ((look & SLOPED) != 0u) {\n"
    "    level = 0u;\n"
    "    if (axis == 1u) {\n"
    "      uint turn = shape >> 31;\n"
    "      uint own = ((gl_VertexID == 3 ? 3u : 1u) + turn) & 3u;\n"
    "      uint triangle = RISE_BITS << 7u * turn | RISE_BITS << 7u * (turn + 2u) | RISE_BITS << 7u * own;\n"
    "      uint rises = look & triangle;\n"
    "      k = (k + turn) & 3u;\n"
    "      if (rises == 0u) {\n"
    "        if ((gl_VertexID == 0 || gl_VertexID == 3) && (shape >> 4 & 15u) == 0u) {\n"
    "          k = turn;\n"
    "        }\n"
    "      } else if (rises != (triangle & WHOLE_RISES)) {\n"
    "        interior = INTERIOR | ((shape & 1u) | (shape >> 3 & 2u) | (shape >> 6 & 4u)) << 29;\n"
    "        vec4 rise = vec4(uvec4(look, look >> 7, look >> 14, look >> 21) & RISE_BITS);\n"
    "        bool near_z = own == 0u || own == 3u;\n"
    "        vec3 n = vec3(near_z ? rise.x - rise.w : rise.y - rise.z, RISE_ONE, own < 2u ? rise.x - rise.y : rise.w - rise.z);\n"
    "#ifdef SHADE\n"
    "        v_face = shade_packed(normalize(n)) << 3 | face;\n"
    "#else\n"
    "        float share = dot(n * n, vec3(n.x > 0.0 ? faces[0].y : faces[0].x, faces[0].w, n.z > 0.0 ? faces[1].y : faces[1].x)) / dot(n, n);\n"
    "        v_face = floatBitsToUint(share) & ~FACE_BITS | face;\n"
    "#endif\n"
    "        slant_slope(quads[at + 3u], shape, face, interior);\n"
    "      }\n"
    "    }\n"
    "    height = float(shape >> 4 & 15u) + float(look >> 7u * k & RISE_BITS) / RISE_ONE;\n"
    "  }\n"
    "#endif\n";
/* Where the quad's corner lies, and what of it the fragment stage takes. */
static const char *const TERRAIN_VS_CORNER =
    "  uint size = 1u << level;\n"
    /* The quad lies on the side of its voxel, or coarse cell, that its face points to. */
    "  uvec3 corner = uvec3(shape & 15u, shape >> 4 & 15u, shape >> 8 & 15u);\n"
    "#ifdef CRACKS\n"
    "  uvec3 voxel = corner;\n"
    "#endif\n"
    "  uint side = face & 1u;\n"
    "#ifdef LADDERS\n"
    /* A ladder's panel lies on the far side of its own voxel, against the wall. */
    "  if (axis != 1u) {\n"
    "    side ^= 1u;\n"
    "  }\n"
    "#endif\n"
    /* Out of the face and along its two edges, then turned to x, y and z by selects: indexing a
       vector by the axis costs every vertex a division by three and three writes to choose among. */
    "  uvec3 along = uvec3(side * size, (k == 1u || k == 2u) ? size : 0u, k >= 2u ? size : 0u);\n"
    "  corner += axis == 0u ? along : axis == 1u ? along.zxy : along.yzx;\n"
    /* A slope's corner stands its rise above its voxel's floor. The fraction is a power of two, so
       two chunks that share a corner round it to one point. */
    "  vec3 place = vec3(corner);\n"
    "  place.y = height < 0.0 ? place.y : height;\n"
    "#ifndef LADDERS\n"
    "  bool slid = (look & (SLOPED | SLID_BIT)) == SLID_BIT;\n"
    "  if (slid) {\n"
    "    place += corner_slide(look, k, axis);\n"
    "  }\n"
    "#endif\n"
    "  v_seen = vec3(header.xyz - eye_chunk.xyz) * CHUNK_METRES + place * VOXEL_METRES - eye_offset.xyz;\n"
    "#ifdef LADDERS\n"
    /* A ladder's face that stands is its panel, on its wall's plane, and is drawn off it toward the
       climber; a run's top, the one that lies, shares no other face's plane. */
    "  if (axis != 1u) {\n"
    "    v_seen[axis] += ((face & 1u) == 1u ? PANEL_GAP : -PANEL_GAP) * VOXEL_METRES;\n"
    "  }\n"
    "#endif\n"
    "  uint lit = light >> (8u * k);\n"
    "  v_light = vec3(float(lit >> 4 & 15u), float(lit & 15u), float(shape >> (23u + 2u * k) & 3u));\n"
    "  v_block = shape >> 12 & 2047u | level << 16;\n"
    "#ifdef LADDERS\n"
    "  v_block |= (look & (RUNGS_ALONG_Z_BIT | JOINED_BITS)) << 21;\n"
    /* The parity of the voxel's coordinate across the ladder, x's or z's. */
    "  v_block |= (shape >> ((look & RUNGS_ALONG_Z_BIT) != 0u ? 8u : 0u) & 1u) << 27u;\n"
    "#endif\n"
    "  v_block |= interior;\n"
    "#ifdef CRACKS\n"
    "#ifdef LADDERS\n"
    "  vec3 crack = crack_point(place, voxel);\n"
    "#else\n"
    "  vec3 crack = slid ? crack_slid(place, face) : crack_point(place, voxel);\n"
    "#endif\n"
    "  v_crack = crack + vec3(header.xyz & 3) * float(" GLSL_VALUE(MORK_CHUNK_EDGE_VOXELS) ");\n"
    /* The grid's number rides in bits of `v_block` nothing else holds. A coarse face spans several
       blocks and names one of them, so a crack on it would lie on the wrong ones: it takes the empty
       grid. */
    "  v_block |= level == 0u ? (grid & 31u) << 11 | (grid >> 5) << 18 : 0u;\n"
    "#endif\n"
    "  gl_Position = view_proj * vec4(v_seen, 1.0);\n"
    "}\n";
/* The vertex stage of trim in place of TERRAIN_VS_FACET, TERRAIN_VS_JOINED and TERRAIN_VS_MAIN: a triangle of
   core/src/world/mesh/trim.rs, the header and the run told as there, its share of the light told as a natural
   facet's is. */
static const char *const TERRAIN_VS_TRIM =
    "const uint FACET_SURFACE = 1u << 21u;\n"
    "flat out vec3 v_normal;\n"
    "flat out ivec3 v_home;\n"
    "#ifdef CRACKS\n"
    /* The voxel that draws the piece, whose cracks it shows, in the coordinates of `v_crack`, which here runs from
       that voxel's corner. */
    "flat out uvec3 v_cracked;\n"
    "const uint CRACKED_BIT = 1u << 14u;\n"
    "#endif\n"
    /* What is too narrow to show from there is not drawn (`mesh::trim::Reach`). */
    "const float REACHES[5] = float[5](1.0e9, float(" GLSL_VALUE(MORK_TRIM_EDGE_METRES) "), float(" GLSL_VALUE(MORK_TRIM_FINE_METRES) "), float("
    GLSL_VALUE(MORK_TRIM_SMALL_METRES) "), float(" GLSL_VALUE(MORK_TRIM_WIDE_METRES) "));\n"
    "vec3 trim_corner(uint word) {\n"
    "  return vec3(ivec3(uvec3(word, word >> 9, word >> 18) & 511u) - 256) / 64.0;\n"
    "}\n"
    "void main() {\n"
    "  uint triangle = uint(gl_InstanceID);\n"
    "  uint run = drawn[triangle / RUN_QUADS];\n"
    "#ifdef CRACKS\n"
    "  uint grid = run >> GRID_SHIFT;\n"
    "  run &= (1u << GRID_SHIFT) - 1u;\n"
    "  v_crack = vec3(0.0);\n"
    "  v_cracked = uvec3(0u);\n"
    "#endif\n"
    "  uint page = run / PAGE_RUNS;\n"
    "  uint slot = run % PAGE_RUNS * RUN_QUADS + triangle % RUN_QUADS;\n"
    "  ivec4 header = headers[page];\n"
    "  v_light = vec3(0.0);\n"
    "  v_seen = vec3(0.0);\n"
    "  v_block = 0u;\n"
    "  v_face = 0u;\n"
    "  v_normal = vec3(0.0);\n"
    "  v_home = ivec3(0);\n"
    "  if (slot > (uint(header.w) & COUNT_MASK)) {\n"
    "    gl_Position = vec4(0.0, 0.0, 0.0, 1.0);\n"
    "    return;\n"
    "  }\n"
    "  uint at = (page * PAGE_QUADS + slot) * QUAD_WORDS;\n"
    "  uvec4 words = uvec4(quads[at], quads[at + 1u], quads[at + 2u], quads[at + 3u]);\n"
    "  uint spare = words.x >> 27 | words.y >> 27 << 5 | words.z >> 27 << 10;\n"
    "  ivec3 cell = ivec3(uvec3(spare, spare >> 4, spare >> 8) & 15u);\n"
    "  vec3 p0 = trim_corner(words.x), p1 = trim_corner(words.y), p2 = trim_corner(words.z);\n"
    "  vec3 place = vec3(cell) + (gl_VertexID == 0 ? p0 : gl_VertexID == 1 ? p1 : p2);\n"
    "  ivec3 chunk = header.xyz - eye_chunk.xyz;\n"
    "  ivec3 centre = cell + ivec3(uvec3(words.w >> 18, words.w >> 22, words.w >> 26) & 15u) - 8;\n"
    "  vec3 off = vec3(chunk) * CHUNK_METRES + (vec3(centre) + 0.5) * VOXEL_METRES - eye_offset.xyz;\n"
    "  uint reaches = words.w >> 15 & 7u;\n"
    "  bool past_fine = reaches == 5u;\n"
    "  float reach = REACHES[past_fine ? 2u : reaches];\n"
    "  if (dot(off, off) > reach * reach != past_fine) {\n"
    "    gl_Position = vec4(0.0, 0.0, 0.0, 1.0);\n"
    "    return;\n"
    "  }\n"
    "  v_home = chunk * " GLSL_VALUE(MORK_CHUNK_EDGE_VOXELS) " + cell;\n"
    "  v_seen = vec3(chunk) * CHUNK_METRES + place * VOXEL_METRES - eye_offset.xyz;\n"
    "  v_light = vec3(float(words.w >> 10 & 15u), float(words.w >> 6 & 15u), 3.0);\n"
    "  v_block = (words.w & 63u) | spare >> 12 << 6 | INTERIOR | FACET_SURFACE;\n"
    /* As a natural facet's, the share of each axis's side by the square of the direction's along it. */
    "  vec3 n = normalize(cross(p1 - p0, p2 - p0));\n"
    "  v_normal = n;\n"
    "#ifdef SHADE\n"
    "  v_face = shade_packed(n) << 3;\n"
    "#else\n"
    "  v_face = ~7u & floatBitsToUint(dot(n * n, vec3(n.x > 0.0 ? faces[0].y : faces[0].x, n.y > 0.0 ? faces[0].w : faces[0].z, n.z > 0.0 ? faces[1].y : faces[1].x)));\n"
    "#endif\n"
    "#ifdef CRACKS\n"
    /* A slate leans as much up as out, and takes its lines from above. What shows none takes the empty grid. */
    "  vec3 lean = abs(n);\n"
    "  uint axis = lean.y > 0.999 * max(lean.x, lean.z) ? 1u : lean.x > lean.z ? 0u : 2u;\n"
    "  v_face |= axis << 1 | (n[axis] > 0.0 ? 1u : 0u);\n"
    "  v_crack = place - vec3(cell);\n"
    "  v_cracked = uvec3((header.xyz & 3) * " GLSL_VALUE(MORK_CHUNK_EDGE_VOXELS) " + cell);\n"
    "  v_block |= (words.w & CRACKED_BIT) != 0u ? (grid & 31u) << 11 | (grid >> 5) << 18 : 0u;\n"
    "#endif\n"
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
   colours are given in linear terms, converted once (`paint_of`); the target is sRGB.

   Each carried light whose grid meets the view is a source of its own, at its level and in its
   colour (D-POPK6KKQKG2YHS3Z). A face of every voxel lights each corner of
   its square from the brightest of the grid's four voxels in front around that corner, as the mesh
   lights its corners, and blends the four corners across the square (task/night-tune DESIGN): every
   corner holds the voxel in front, so the face is never below the sim there, and the light is
   continuous from square to square, fading out across the voxel past the last one lit. That costs
   four reads of a light's grid, as the nine voxels the four corners take lie in four of its packed
   blocks. A coarse face takes the brighter of the cells pooled at its step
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
    "in vec3 v_light;\n"
    "in vec3 v_seen;\n"
    "flat in uint v_block;\n"
    "flat in uint v_face;\n"
    "const uint KINDS = " GLSL_VALUE(MORK_BLOCK_KINDS) "u;\n"
    /* An open corner's occlusion: the most its two bits hold. */
    "const float OPEN = 3.0;\n"
    "const float VOXEL_METRES = float(" GLSL_VALUE(MORK_CHUNK_EDGE_METRES) ") / float(" GLSL_VALUE(
        MORK_CHUNK_EDGE_VOXELS) ");\n"
    "#ifdef LADDERS\n"
    /* A ladder's bits of `v_block`. */
    "const uint RUNGS_ALONG_Z = 1u << 24u;\n"
    "const uint JOINED_LOW = 1u << 25u;\n"
    "const uint JOINED_HIGH = 1u << 26u;\n"
    "const uint ODD_ACROSS = 1u << 27u;\n"
    /* Whether the point `p`, in voxels, of a ladder's face `face` whose `v_block` is `block` is cut
       away: a ladder's face is drawn only where its rails and rungs are. The rails run along the climb
       near each voxel's sides across the ladder, and two rungs a voxel cross between them. A side that
       another ladder adjoins has no rail, and the rungs reach the voxel's edge there, so that ladders
       side by side are one. A run's top climbs toward its wall, as the climber goes over it. */
    "bool cut(vec3 p, uint block, uint face) {\n"
    "  uint across = (block & RUNGS_ALONG_Z) != 0u ? 2u : 0u;\n"
    "  uint climb = 3u - (face >> 1) - across;\n"
    /* The point's offset from the middle of the face's own voxel, right a little past either edge,
       where `fract` would take it for the next voxel's: the voxel's parity says which it is. `p` is
       counted from the eye's chunk, so a chunk's edge is an even number of voxels. */
    "  float parity = (block & ODD_ACROSS) != 0u ? 1.0 : 0.0;\n"
    "  float off_middle = mod(p[across] - parity + 0.5, 2.0) - 1.0;\n"
    "  bool joined = (block & (off_middle < 0.0 ? JOINED_LOW : JOINED_HIGH)) != 0u;\n"
    "  float from_middle = abs(off_middle);\n"
    "  bool rail = !joined && from_middle > 0.32 && from_middle < 0.44;\n"
    "  bool rung = (joined || from_middle < 0.44) && abs(fract(p[climb] * 2.0) - 0.5) < 0.1;\n"
    "  return !rail && !rung;\n"
    "}\n"
    "#endif\n"
    /* The bits of `v_face` that hold the facing; above them lie an interior's shade, and for a slant's slope the
       voxels round it that light it. */
    "const uint FACE_BITS = 7u;\n"
    /* A slope's bit of `v_block` that says the triangle is inside its voxel. */
    "const uint INTERIOR = 1u << 28u;\n"
    /* A multi-voxel natural facet triangle, lit from its own position nudged along `face` rather
       than clamped by one voxel's parity (`held_inside`). Without INTERIOR, a voxel's face that natural ground cuts. */
    "const uint FACET_SURFACE = 1u << 21u;\n"
    /* A slant's slope, whose voxel is shut to light and which is lit from the open ones over and before it; the two
       bits above say which way it rises. */
    "const uint SLANT = 1u << 22u;\n"
    /* One of a course of them drawn as one, which has no parity along the course (`held_on_course`). */
    "const uint COURSE = 1u << 25u;\n"
    /* The way the slant of `v_block` `block` rises, a voxel's step. */
    "ivec3 uphill_of(uint block) {\n"
    "  int way = (block >> 24 & 1u) == 0u ? 1 : -1;\n"
    "  return (block >> 23 & 1u) == 1u ? ivec3(way, 0, 0) : ivec3(0, 0, way);\n"
    "}\n"
    /* How far inside its voxel an interior's point is held to choose what carried light reads, in
       voxels: past the rounding of a point counted from the eye's chunk, and under the light check's
       margin, a 1024th. A beam's walk ends at the point unheld, as the sim's and the check's do: moved,
       it can pass the other side of a corner. */
    "const float HOLD = 1.0 / 4096.0;\n"
    /* The point `p`, in voxels, of an interior of `v_block` `block`, held inside the voxel that
       triangle lies in, which the voxel's parity names: rounding can put a point by a side or a
       ceiling in the next voxel. */
    "vec3 held_inside(vec3 p, uint block) {\n"
    "  vec3 parity = vec3(uvec3(block >> 29, block >> 30, block >> 31) & 1u);\n"
    "  vec3 low = parity + 2.0 * floor((p - parity + 0.5) * 0.5);\n"
    "  return clamp(p, low + HOLD, low + 1.0 - HOLD);\n"
    "}\n"
    /* The same along a course of `v_face` `face`, whose place on that axis is `p`: held inside its two ends, past
       which other voxels light another slope. Where two of its voxels meet, either lights it alike. It names its
       first voxel by 32, two chunks, and is a chunk long at most, so the one near `p` is the one meant. */
    "float held_on_course(float p, uint face) {\n"
    "  float first = float(face >> 15 & 31u);\n"
    "  first += 32.0 * floor((p - first + 8.0) / 32.0);\n"
    "  return clamp(p, first + HOLD, first + float(face >> 20) - HOLD);\n"
    "}\n"
    /* The steps coarser than every voxel a quad of `v_block` `block` was meshed at. */
    "int coarse_of(uint block) {\n"
    "  return int(block >> 16 & 3u);\n"
    "}\n"
    /* The outward normal of a face of `face`: its axis, then its side. */
    "#ifndef TRIM\n"
    "vec3 normal_of(uint face) {\n"
    "  vec3 normal = vec3(0.0);\n"
    "  normal[face >> 1] = (face & 1u) == 1u ? 1.0 : -1.0;\n"
    "  return normal;\n"
    "}\n"
    "#endif\n"
    SKY_GLSL;
/* The fragment stage past the beams' and carried lights' declarations, in parts joined at init, each within the
   longest string C promises to take. */
/* Light `i`'s level at the point `p`, held inside its voxel `voxel`, of the slope of a slant that rises toward
   `uphill`. As on a face of every voxel each corner takes the brightest of the open voxels it sees and the four are
   blended. A course's upper corners are the next one's lower ones, and both look at the same: over the edge between
   the two lie, along the slope, the voxel before the lower one, the one over it, which is before the upper one, and
   the one over that. So a slope in its middle row reads four voxels, two for each edge and one on, in three rows from
   side to side, and is never darker than the brighter of the two its own slope opens to, over it and before it.
   `reached` has a bit for each of the twelve, by `k`: the mesher's word on which of them see the slope
   (core/src/world/mesh/facets/shapes.rs, slope_reach), as a lamp's levels say nothing of a wall between. */
static const char *const TERRAIN_FS_SLANT =
    "float slant_level(int i, vec3 p, ivec3 voxel, ivec3 uphill, uint reached) {\n"
    "  ivec3 side = abs(uphill.zyx);\n"
    "  ivec3 corner = carried_at[i].xyz;\n"
    "  vec3 low = vec3(0.0), high = vec3(0.0);\n"
    "  for (int k = 0; k < 12; k++) {\n"
    "    if ((reached >> k & 1u) == 0u) {\n"
    "      continue;\n"
    "    }\n"
    "    int row = k >> 2, along = (k & 3) - 2;\n"
    "    ivec3 at = voxel + uphill * along + ivec3(0, along + 1, 0) + side * (row - 1);\n"
    "    float level = carried_level(carried_block(i, (at >> 1) - (corner >> 1)), carried_shift(at));\n"
    "    low[row] = max(low[row], along < 1 ? level : 0.0);\n"
    "    high[row] = max(high[row], along > -2 ? level : 0.0);\n"
    "  }\n"
    "  vec3 in_it = p - vec3(voxel);\n"
    "  vec2 edges = mix(max(low.xy, low.yz), max(high.xy, high.yz), in_it.y);\n"
    "  return mix(edges.x, edges.y, dot(in_it, vec3(side)));\n"
    "}\n";
/* How the ground's rule reads a carried light's voxels: a layer of four blocks at a time, the ones around the point,
   and from three such layers the levels of a column of four voxels, four bits each, the lowest first. `odd` says on
   which axes the lowest voxel is the second of its block, and `way` which column it is, from the lowest corner. */
static const char *const TERRAIN_FS_LAYERS =
    "uvec4 carried_blocks(int i, ivec3 at) {\n"
    "  return uvec4(carried_block(i, at), carried_block(i, at + ivec3(1, 0, 0)),\n"
    "               carried_block(i, at + ivec3(0, 0, 1)), carried_block(i, at + ivec3(1, 0, 1)));\n"
    "}\n"
    "uint carried_column(uvec4 b0, uvec4 b1, uvec4 b2, ivec3 odd, ivec2 way) {\n"
    "  ivec2 at = way + odd.xz;\n"
    "  int word = (at.x >> 1) + (at.y >> 1) * 2;\n"
    "  int shift = (at.x & 1) << 2 | (at.y & 1) << 3;\n"
    "  uvec3 up = uvec3(b0[word], b1[word], b2[word]) >> shift;\n"
    "  uvec3 pairs = up & 15u | up >> 12 & 240u;\n"
    "  uint column = pairs.x | pairs.y << 8 | pairs.z << 16;\n"
    "  return odd.y == 0 ? column & 65535u : column >> 4 & 65535u;\n"
    "}\n"
    /* Which corners of the middle column's square the column at `way` of three by three touches. */
    "bvec4 corners_by(ivec2 way) {\n"
    "  return bvec4(way.x < 2 && way.y < 2, way.x > 0 && way.y < 2, way.x < 2 && way.y > 0, way.x > 0 && way.y > 0);\n"
    "}\n";
/* How lit carried light `i` draws natural ground at `p`, from the voxels in the ground's own layer, the one under it
   and the two over it, three by three around the point, whichever way the facet faces. A light's grid says 0 of a
   voxel the ground shuts, though the ground may end anywhere in it: such a voxel takes the level of the one over it,
   as the baked light has it, and so the ground is never darker than its voxel. Between two layers the level goes
   over by the height, the brighter side of a layer's edge counting on both sides of it, so that a slope has no step
   where it leaves a layer. A roof keeps a light under it off the ground on top, and the ground itself may be that
   roof: of two layers the lower one's level counts in a column only where it is at most one over the upper one's, as
   it is wherever light goes from one to the other, and so what shines under a roof fades toward the layer over it.
   The point's own voxel always counts: it is in the layer under for a point looked at from a hair over it. On steep
   ground and in a hollow the ground may shut the layer over the point's too, and the light is in the one over that:
   a column takes it where the facet's plane, which faces `outward`, passes over the middle of the voxel, by which
   the ground fills it. The grid alone cannot tell such a voxel from a floor lying on the ground: where the plane
   leaves the one over the point open, yet it is dark under one lit past a level, as no open voxel is, a floor is
   there, and no column takes the light over it.

   Ground that leans out has a rule of its own, as what is over it is behind it: each voxel has one level, which the
   voxel and the facet's plane alone tell. One the plane goes through has the sim's for ground in it: its own, or where
   that is dark the one over it. One before the plane has its own, and one behind it none, as it is in the ground.

   Whichever way the ground leans, it is lit by no more than twice the brightest voxel before the plane or, if that is
   more, the sim's level for the point. So a lamp in a tunnel under a thin crust, all of whose light is behind the
   plane, lights nothing outside, and a light that is seen from both sides of an edge shows no step there.

   The nine columns are gone through one by one, and each is done with before the next, so that few values are held at
   once: the GPU keeps room for the most a stage ever holds in every pixel it draws, and draws the fewer at once the
   more that is, whether or not they come here. */
static const char *const TERRAIN_FS_GROUND =
    "float ground_level(int i, vec3 p, vec3 outward) {\n"
    "  bool leans = outward.y <= -1.0 / 64.0;\n"
    "  vec3 r = p + vec3(0.0, leans ? 0.0 : 1.0 / 256.0, 0.0);\n"
    "  ivec3 voxel = ivec3(floor(r)), lowest = voxel - 1;\n"
    "  vec3 in_it = r - vec3(voxel);\n"
    "  ivec3 at = (lowest >> 1) - (carried_at[i].xyz >> 1);\n"
    "  ivec3 odd = lowest & 1;\n"
    /* How far the middle of the voxel over the point's lies past the plane, and whether the layer over that one may
       count: where the ground fills any of the nine around it, as on steep ground and in a hollow, or leans out. */
    "  float past = dot(outward, vec3(0.5, 1.5, 0.5) - in_it);\n"
    "  bool climbs = leans || past - abs(outward.x) - abs(outward.z) < 1.0 / 128.0;\n"
    /* Four layers from an even one lie in two layers of blocks, from an odd one in three. */
    "  uvec4 b0 = carried_blocks(i, at), b1 = carried_blocks(i, at + ivec3(0, 1, 0));\n"
    "  if (!climbs && (b0 | b1) == uvec4(0u)) {\n"
    "    return 0.0;\n"
    "  }\n"
    "  uvec4 b2 = climbs && odd.y == 1 ? carried_blocks(i, at + ivec3(0, 2, 0)) : uvec4(0u);\n"
    /* The nine columns, two in a word, as the blocks take more room. */
    "  uint columns[5] = uint[5](0u, 0u, 0u, 0u, 0u);\n"
    "  for (int k = 0; k < 9; k++) {\n"
    "    columns[k >> 1] |= carried_column(b0, b1, b2, odd, ivec2(k % 3, k / 3)) << 16 * (k & 1);\n"
    "  }\n"
    "  uvec4 middle = uvec4(columns[2]) >> uvec4(0u, 4u, 8u, 12u) & 15u;\n"
    /* Whether no floor lies on the ground over the point. */
    "  bool bare = past < 1.0 / 128.0 || middle.z > 0u || middle.w <= 1u;\n"
    "  float within = in_it.y < 1.0 / 256.0 ? 15.0 : 1.0;\n"
    /* The corners of the square in the layer under the point's middle and in the one over it, and the brightest voxel
       before the plane, those of the fourth layer apart: they count only where some column asks for that layer. */
    "  vec4 low = vec4(0.0), high = vec4(0.0);\n"
    "  float before = 0.0, fourth = 0.0;\n"
    "  bool asks = false;\n"
    "  for (int k = 0; k < 9; k++) {\n"
    "    ivec2 way = ivec2(k % 3, k / 3);\n"
    "    vec4 levels = vec4(uvec4(columns[k >> 1]) >> uvec4(0u, 4u, 8u, 12u) + 16u * uint(k & 1) & 15u);\n"
    "    float off = past + outward.x * float(way.x - 1) + outward.z * float(way.y - 1);\n"
    "    vec2 column;\n"
    "    if (leans) {\n"
    /* The plane goes through a voxel whose middle is no farther from it than `reach`. Past that its part fades out over a
       32nd of a voxel, so that where the plane only touches a voxel, rounding tells no two pixels apart. */
    "      float reach = dot(abs(outward), vec3(0.5)) + 1.0 / 128.0;\n"
    "      for (int layer = 0; layer < 4; layer++) {\n"
    "        float past_it = off + outward.y * float(layer - 2);\n"
    "        float level = levels[layer];\n"
    "        before = max(before, past_it >= -1.0 / 128.0 ? level : 0.0);\n"
    "        if (layer < 3) {\n"
    "          float cut = clamp((reach - abs(past_it)) * 32.0 + 1.0, 0.0, 1.0);\n"
    "          float seen = level > 0.0 ? level * (past_it >= 0.0 ? 1.0 : cut) : levels[layer + 1] * cut;\n"
    "          column.x = layer == 0 ? seen : layer == 1 ? max(column.x, seen) : column.x;\n"
    "          column.y = layer == 1 ? seen : layer == 2 ? max(column.y, seen) : 0.0;\n"
    "        }\n"
    "      }\n"
    "    } else {\n"
    "      bool shut = levels.y + levels.z == 0.0;\n"
    "      vec2 more = k == 4 ? vec2(within, 15.0) : vec2(1.0);\n"
    "      column.x = max(levels.x <= levels.y + more.x ? levels.x : 0.0, levels.y > 0.0 ? levels.y : levels.z);\n"
    "      column.y = max(levels.y <= levels.z + more.y ? levels.y : 0.0, levels.z);\n"
    "      column.y = shut && climbs && bare && off < 1.0 / 128.0 ? levels.w : column.y;\n"
    "      asks = asks || climbs && shut;\n"
    "      vec3 fore = levels.xyz * step(outward.y * vec3(2.0, 1.0, 0.0), vec3(off + 1.0 / 128.0));\n"
    "      before = max(before, max(fore.x, max(fore.y, fore.z)));\n"
    "      fourth = max(fourth, levels.w * step(-1.0 / 128.0, off + outward.y));\n"
    "    }\n"
    "    bvec4 by = corners_by(way);\n"
    "    low = max(low, mix(vec4(0.0), vec4(column.x), by));\n"
    "    high = max(high, mix(vec4(0.0), vec4(column.y), by));\n"
    "  }\n"
    "  vec4 corners = mix(low, high, in_it.y);\n"
    "  vec2 ends = mix(corners.xy, corners.zw, in_it.z);\n"
    "  float most = max(max(before, asks ? fourth : 0.0), float(middle.y > 0u ? middle.y : middle.z));\n"
    "  return min(mix(ends.x, ends.y, in_it.x), most * 2.0);\n"
    "}\n";
static const char *const TERRAIN_FS_LOOK =
    "uniform vec4 fog;\n"
    "uniform vec4 curve;\n"
    FACES_GLSL
    "layout(location = 0) out vec4 frag;\n"
    "#ifndef TRIM\n"
    "uniform vec4 colours[KINDS];\n"
    "uniform vec4 dirts[KINDS];\n"
    "#endif\n";
static const char *const TERRAIN_FS_CARRIED =
    "#ifndef TRIM\n"
    /* Light `i`'s `level` at `voxel` or, where that is 0, the one it gives the voxel over that. */
    "float level_or_over(int i, ivec3 voxel, float level) {\n"
    "  ivec3 over = voxel + ivec3(0, 1, 0);\n"
    "  ivec3 at = (over >> 1) - (carried_at[i].xyz >> 1);\n"
    "  return level > 0.0 ? level : carried_level(carried_block(i, at), carried_shift(over));\n"
    "}\n"
    /* Half a voxel out of the face. */
    "vec3 out_of_face() {\n"
    "  uint axis = (v_face & FACE_BITS) >> 1;\n"
    "  vec3 out_of = vec3(0.0);\n"
    "  out_of[axis] = (v_face & 1u) == 1u ? 0.5 : -0.5;\n"
    "  return out_of;\n"
    "}\n"
    /* Light `i`'s level at `r`, a point of the layer of voxels a face of every voxel is lit from: the square it is in
       blends its four corners, each the brightest of the four voxels around it, from the nine around the square. */
    "float square_level(int i, vec3 r) {\n"
    "  uint axis = (v_face & FACE_BITS) >> 1;\n"
    "  uint ua = (axis + 1u) % 3u, va = (axis + 2u) % 3u;\n"
    "  ivec3 square = ivec3(floor(r));\n"
    "  float gu = r[ua] - float(square[ua]), gv = r[va] - float(square[va]);\n"
    "  ivec3 du = ivec3(0), dv = ivec3(0);\n"
    "  du[ua] = 1;\n"
    "  dv[va] = 1;\n"
    "  ivec3 lowest = square - du - dv;\n"
    /* A face that natural ground cuts. The ground may shut the voxel before it and leave a strip of the face to be
       seen, which is lit from the voxel over that, as the ground itself is: only where the voxel over the one before the
       face is lit, so that no light comes over what stands on the ground there; then those beside it are open to that
       one, whatever shuts the voxels under them. */
    "  bool strip = (v_block & (INTERIOR | FACET_SURFACE)) == FACET_SURFACE && level_or_over(i, square, 0.0) > 0.0;\n"
    /* The nine voxels go from `lowest`, three along each side of the square, and three in a row meet two blocks. */
    "  ivec3 at = (lowest >> 1) - (carried_at[i].xyz >> 1);\n"
    "  uint blocks[4] = uint[4](carried_block(i, at), carried_block(i, at + du),\n"
    "                           carried_block(i, at + dv), carried_block(i, at + du + dv));\n"
    "  int odd_u = lowest[ua] & 1, odd_v = lowest[va] & 1;\n"
    "  vec4 corners = vec4(0.0);\n"
    "  for (int k = 0; k < 9; k++) {\n"
    "    ivec2 way = ivec2(k % 3, k / 3);\n"
    "    ivec3 voxel = lowest + du * way.x + dv * way.y;\n"
    "    uint block = blocks[(way.x + odd_u >> 1) + 2 * (way.y + odd_v >> 1)];\n"
    "    float level = carried_level(block, carried_shift(voxel));\n"
    "    if (strip) {\n"
    "      level = level_or_over(i, voxel, level);\n"
    "    }\n"
    "    corners = max(corners, mix(vec4(0.0), vec4(level), corners_by(way)));\n"
    "  }\n"
    "  vec2 ends = mix(corners.xz, corners.yw, gu);\n"
    "  return mix(ends.x, ends.y, gv);\n"
    "}\n"
    /* Light `i`'s level at the point `p` of a face of cells `coarse` steps coarser than every voxel. */
    "float coarse_level(int i, vec3 p, int coarse) {\n"
    "  uint axis = (v_face & FACE_BITS) >> 1;\n"
    "  uint ua = (axis + 1u) % 3u, va = (axis + 2u) % 3u;\n"
    "  vec3 out_of = out_of_face();\n"
    "  ivec3 normal = ivec3(sign(out_of));\n"
    /* The voxel in front, from either side of the point along the face: a point on the edge between two
       squares, as where a floor meets a wall, takes both, so it is never lit from the wrong one alone. */
    "  vec3 nudge = vec3(1.0 / 256.0);\n"
    "  nudge[axis] = 0.0;\n"
    "  ivec3 front = ivec3(floor(p + out_of - nudge));\n"
    "  ivec3 beyond = ivec3(floor(p + out_of + nudge));\n"
    /* The cells pooled at the face's step that hold the voxels in front, and those behind them. */
    "  ivec3 first = carried_at[i].xyz >> coarse;\n"
    "  ivec3 cell = (front >> coarse) - first;\n"
    "  ivec3 across = (beyond >> coarse) - first;\n"
    "  ivec3 behind = ((front - normal) >> coarse) - first - cell;\n"
    "  float level = max(carried_cell(i, coarse, cell), carried_cell(i, coarse, cell + behind));\n"
    "  if (cell != across) {\n"
    "    ivec3 cell_u = cell, cell_v = cell;\n"
    "    cell_u[ua] = across[ua];\n"
    "    cell_v[va] = across[va];\n"
    "    level = max(level, max(carried_cell(i, coarse, cell_u), carried_cell(i, coarse, cell_u + behind)));\n"
    "    level = max(level, max(carried_cell(i, coarse, cell_v), carried_cell(i, coarse, cell_v + behind)));\n"
    "    level = max(level, max(carried_cell(i, coarse, across), carried_cell(i, coarse, across + behind)));\n"
    "  }\n"
    "  return level;\n"
    "}\n";
/* The carried lights one by one. What a kind of face is lit by is worked out in its own function, for each light anew:
   worked out before, it would be held for every kind (TERRAIN_FS_GROUND). */
static const char *const TERRAIN_FS_CARRIED_EACH =
    /* The carried lights' brightest level at the face, their colours gathered into `tint` and `most`. */
    "float carried_light(inout vec3 tint, inout float most) {\n"
    "  int coarse = coarse_of(v_block);\n"
    /* The facet's own normal, toward the eye, which is at the origin. */
    "  vec3 outward = cross(dFdx(v_seen), dFdy(v_seen));\n"
    "  outward = normalize(faceforward(outward, v_seen, outward));\n"
    /* The voxels a face reads lie within three cell edges of the voxel in front along the axes
       together, and the middle of that voxel within two voxels of the point; those natural ground reads, one along
       each side and two up, are no farther. */
    "  float margin = float(3 << coarse) + 2.5;\n"
    /* Natural ground has a rule of its own, and the light any face can take is from no nearer the light than the
       point by `nearer`. */
    "  bool blends = coarse == 0 && (v_block & (INTERIOR | FACET_SURFACE)) == (INTERIOR | FACET_SURFACE);\n"
    "  float nearer = blends ? 2.5 + 1.0 / 32.0 : margin;\n"
    "  float brightest = 0.0, run = 0.0;\n"
    /* The light's index, the same in every fragment, so a light's uniforms are read once for many;
       a run's end is the light before it of another colour, gathered at nothing where nothing lit. */
    "  for (int i = 0; i < carried_count.x; i++) {\n"
    "    if (i > 0 && carried_colour[i].rgb != carried_colour[i - 1].rgb) {\n"
    "      carried_tint(tint, most, curve, run, carried_colour[i - 1].rgb);\n"
    "      run = 0.0;\n"
    "    }\n"
    "    vec3 p = v_seen / VOXEL_METRES + carried_eye.xyz;\n"
    "    float away = dot(abs(p - carried_reach[i].xyz), vec3(1.0));\n"
    "    if (away > carried_reach[i].w + margin) {\n"
    "      continue;\n"
    "    }\n"
    /* Nor one that can add nothing to what is gathered: a light's level falls by one a voxel at least. Natural ground
       blends levels, each voxel by how near it is, so together they are nearer the light than the point by no more
       than half a voxel along each side and one and a half up, and a hair for the way the point is looked at. Where
       some of them are past the light's end, at 0 and not under it, none is lit by 3. */
    "    float at_most = max(carried_colour[i].w + nearer - away, blends ? 3.0 : 0.0);\n"
    "    if (at_most <= run || !carried_shows(tint, curve, at_most, carried_colour[i].rgb)) {\n"
    "      continue;\n"
    "    }\n"
    "    float level;\n"
    "    if ((v_block & SLANT) != 0u) {\n"
    "      vec3 r = held_inside(p, v_block);\n"
    "      vec3 course = vec3(abs(uphill_of(v_block).zyx));\n"
    "      r = (v_block & COURSE) != 0u ? mix(r, vec3(held_on_course(dot(p, course), v_face)), course) : r;\n"
    "      level = slant_level(i, r, ivec3(floor(r)), uphill_of(v_block), v_face >> 3);\n"
    "    } else if (blends) {\n"
    "      level = ground_level(i, p, outward);\n"
    "    } else if (coarse == 0) {\n"
    /* An interior is lit from the layer of its own voxel, a face from the one in front. */
    "      level = square_level(i, (v_block & INTERIOR) != 0u ? held_inside(p, v_block) : p + out_of_face());\n"
    "    } else {\n"
    "      level = coarse_level(i, p, coarse);\n"
    "    }\n"
    "    run = max(run, level);\n"
    "    brightest = max(brightest, level);\n"
    "  }\n"
    "  carried_tint(tint, most, curve, run, carried_colour[carried_count.x - 1].rgb);\n"
    "  return brightest;\n"
    "}\n"
    "#endif\n";
/* What trim draws by in place of a face: its light, read as the mesh read the sky's and the lamps' for it, from
   the voxel it is drawn from, the next ones the way it faces, the point's own and the one over that, of which a
   shut one holds none, and its colour. */
static const char *const TERRAIN_FS_TRIM =
    "#ifdef TRIM\n"
    "flat in vec3 v_normal;\n"
    "flat in ivec3 v_home;\n"
    "uniform vec4 trim_colours[" GLSL_VALUE(MORK_TRIM_COLOURS) "];\n"
    "float carried_light(inout vec3 tint, inout float most) {\n"
    "  vec3 off = abs(v_normal);\n"
    "  ivec3 way = ivec3(sign(v_normal));\n"
    "  ivec3 over = off.y >= max(off.x, off.z) ? ivec3(0, way.y, 0) : off.x >= off.z ? ivec3(way.x, 0, 0) : ivec3(0, 0, way.z);\n"
    /* Beside an upright one, the voxel over it: what stands in a row is lit from there. */
    "  ivec3 beside = over.y == 0 ? ivec3(0, 1, 0) : off.x >= off.z ? ivec3(way.x, 0, 0) : ivec3(0, 0, way.z);\n"
    "  ivec3 here = ivec3(floor(v_seen / VOXEL_METRES + carried_eye.xyz + v_normal / 512.0));\n"
    /* A slate laps over the next block's slant, whose voxel is shut: it is lit from over that, unless it is an
       underside. */
    "  ivec3 over_here = here + ivec3(0, -v_normal.y > 2.0 * max(off.x, off.z) ? 0 : 1, 0);\n"
    "  float brightest = 0.0;\n"
    "  for (int i = 0; i < carried_count.x; i++) {\n"
    "    vec3 apart = abs(vec3(v_home) + 0.5 - carried_reach[i].xyz);\n"
    /* A piece lies within 4 voxels of its home on each axis, and most by it. */
    "    if (apart.x + apart.y + apart.z > carried_reach[i].w + 12.0) {\n"
    "      continue;\n"
    "    }\n"
    "    ivec3 first = carried_at[i].xyz >> 1;\n"
    "    float level = 0.0;\n"
    "    for (int k = 0; k < 5; k++) {\n"
    "      ivec3 at = k == 3 ? here : k == 4 ? over_here : v_home + (k == 0 ? ivec3(0) : k == 1 ? over : beside);\n"
    "      level = max(level, carried_level(carried_block(i, (at >> 1) - first), carried_shift(at)));\n"
    "    }\n"
    "    carried_tint(tint, most, curve, level, carried_colour[i].rgb);\n"
    "    brightest = max(brightest, level);\n"
    "  }\n"
    "  return brightest;\n"
    "}\n"
    /* A triangle has its own, so what the face's word says is not read. */
    "vec3 normal_of(uint face) {\n"
    "  return v_normal;\n"
    "}\n"
    /* Eight steps of tone, from 0.79 to 1.20. */
    "vec3 trim_colour(uint block) {\n"
    "  return trim_colours[block & 63u].rgb * (0.79 + 0.41 / 7.0 * float(block >> 6 & 7u));\n"
    "}\n"
    "#endif\n";

/* The cracks of a damaged block, which darken its own colour, before light, hue and fog, so that a
   crack is dark by night and fades with the fog. The lines come from a texture made once
   (crack_pattern.h), a block taking one of its variants by its place. */
static const char *const TERRAIN_FS_CRACKS =
    "#ifdef CRACKS\n"
    "in vec3 v_crack;\n"
    "#ifdef TRIM\n"
    "flat in uvec3 v_cracked;\n"
    "#endif\n"
    "layout(std430, binding = " GLSL_VALUE(CRACKS_BINDING) ") readonly buffer Cracks { uint crack_grids[]; };\n"
    "uniform sampler2DArray crack_faces;\n"
    "uniform vec4 crack_colour;\n"
    /* Each stage's opacity, half width in voxels and density. */
    "uniform vec4 crack_stages[3];\n"
    "const uint GRID_WORDS = " GLSL_VALUE(MORK_CRACK_GRID_WORDS) "u;\n"
    "const uint VARIANTS = " GLSL_VALUE(CRACK_VARIANTS) "u;\n"
    "const float TEXELS = " GLSL_VALUE(CRACK_TEXELS) ".0;\n"
    "const float REACH = " GLSL_VALUE(CRACK_REACH) ";\n"
    /* How far `p`, in its voxel, lies from the nearest line `stage` draws on the face it is on. */
    "float crack_away(vec3 p, uvec3 voxel, uint stage) {\n"
    "  uint face = v_face & FACE_BITS;\n"
    "  uint axis = face >> 1;\n"
    "  vec2 across = axis == 0u ? p.yz : axis == 1u ? p.zx : p.xy;\n"
    "  uint mixed = voxel.x * 73856093u ^ voxel.y * 19349663u ^ voxel.z * 83492791u;\n"
    "  uint variant = ((mixed ^ mixed >> 13) * 1274126177u >> 16) % VARIANTS;\n"
    "  vec2 at = (across * (TEXELS - 1.0) + 0.5) / TEXELS;\n"
    "  return textureLod(crack_faces, vec3(at, float(variant * 6u + face)), 0.0)[stage - 1u] * REACH;\n"
    "}\n"
    /* `footprint` is the point's reach across a pixel. */
    "vec3 cracked(vec3 albedo, float footprint) {\n"
    "  uint grid = v_block >> 11 & 31u | (v_block >> 18 & 7u) << 5;\n"
    "#ifdef TRIM\n"
    /* Past its voxel's sides, where a slate laps over the next, the lines go back the way they came. */
    "  uvec3 voxel = v_cracked;\n"
    "  vec3 p = 1.0 - abs(1.0 - mod(v_crack, 2.0));\n"
    "#else\n"
    "  uvec3 voxel = uvec3(v_crack);\n"
    "  vec3 p = v_crack - vec3(voxel);\n"
    "#endif\n"
    "  uvec3 local = voxel & 15u;\n"
    "  uint index = local.x + 16u * local.z + 256u * local.y;\n"
    "  uint stage = crack_grids[grid * GRID_WORDS + index / 16u] >> (index % 16u * 2u) & 3u;\n"
    "  if (stage == 0u) {\n"
    "    return albedo;\n"
    "  }\n"
    "  vec4 look = crack_stages[stage - 1u];\n"
    "  float away = crack_away(p, voxel, stage);\n"
    /* A line covers no more of a pixel wider than it than its width over the pixel's: without the
       cap a face far off or seen along itself comes near to half dark all over. */
    "  float pixel = max(footprint, 1e-6);\n"
    "  float covered = clamp((look.y - away) / pixel + 0.5, 0.0, min(2.0 * look.y / pixel, 1.0));\n"
    "  return mix(albedo, crack_colour.rgb, covered * look.x);\n"
    "}\n"
    "#endif\n";

static const char *const TERRAIN_FS_MAIN =
    "#ifndef TRIM\n"
    /* Applies panel dirt and tone variation before cracks and lighting; tone 0 leaves unfinished
       blocks, slopes, ladders and natural facets untouched. */
    "vec3 finished(vec3 colour, uint block) {\n"
    "  uint tone = block >> 6 & 7u, dirt = block >> 9 & 3u;\n"
    "  if (tone == 0u) {\n"
    "    return colour;\n"
    "  }\n"
    "  vec4 soil = dirts[min(block & 63u, KINDS - 1u)];\n"
    "  if (dirt != 0u) {\n"
    "    colour = mix(colour, soil.rgb, 0.375 + 0.175 * float(dirt));\n"
    "  }\n"
    "  return colour * (1.0 + soil.a * (float(tone) - 4.0) / 3.0);\n"
    "}\n"
    "#endif\n"
    "void main() {\n"
    /* Before the discard: past one that a neighbouring pixel did not take, GLSL promises no derivative. */
    "#ifdef CRACKS\n"
    "  float footprint = max(length(dFdx(v_crack)), length(dFdy(v_crack)));\n"
    "#endif\n"
    "#ifdef LADDERS\n"
    "  if (cut(v_seen / VOXEL_METRES + carried_eye.xyz, v_block, v_face)) {\n"
    "    discard;\n"
    "  }\n"
    "#endif\n"
    "  int coarse = coarse_of(v_block);\n"
    "  float sky_level = sky_lit(v_light.x);\n"
    "  vec3 tint = vec3(0.0);\n"
    "  float most = 0.0;\n"
    "  float carried = 0.0;\n"
    /* The dearest light last, as it is read only where it can add to the others. A carried light asks for them at each
       pixel; with beams alone the sky's and the blocks' hues are taken where a beam reaches (`beam_at`). */
    "  if (carried_count.x > 0) {\n"
    "    carried_tint(tint, most, curve, sky_level, sky_light.rgb);\n"
    "    carried_tint(tint, most, curve, v_light.y, vec3(1.0));\n"
    "  }\n"
    "  if (beam_count.x > 0) {\n"
    "    vec3 p = v_seen / VOXEL_METRES + carried_eye.xyz;\n"
    "    vec3 normal = normal_of(v_face & FACE_BITS);\n"
    /* A slant's slope is left along its own normal, and an interior's walk on the ground's slopes ends at the
       point itself, with no nudge out of a face. */
    "    if ((v_block & SLANT) != 0u) {\n"
    "      normal = (vec3(0.0, 1.0, 0.0) - vec3(uphill_of(v_block))) * sqrt(0.5);\n"
    "    } else if ((v_block & INTERIOR) != 0u && (v_block & FACET_SURFACE) == 0u) {\n"
    "      normal = vec3(0.0);\n"
    "    }\n"
    "    carried = beam_light(p, normal, coarse > 0, curve, vec2(sky_level, v_light.y), sky_light.rgb, tint, most);\n"
    "  }\n"
    "  if (carried_count.x > 0) {\n"
    "    carried = max(carried, carried_light(tint, most));\n"
    "  }\n"
    "  float level = max(max(sky_level, v_light.y), carried);\n"
    "  float bright = brightness(curve, level);\n"
    "  float open = mix(curve.y, 1.0, v_light.z / OPEN);\n"
    "#ifdef SHADE\n"
    /* The packed shade of a slant's slope or a side is ready, any other interior's is the vertex stage's, in the bits
       above the facing. Picked first and unpacked once, and only now: while the lights are gathered it takes no room. */
    "  uint told = (v_block & SLANT) != 0u ? shade_ready(6u + (v_block >> 23 & 3u))\n"
    "            : (v_block & INTERIOR) != 0u ? v_face >> 3 : shade_ready(v_face & FACE_BITS);\n"
    "  vec3 face = shade_unpacked(told, v_light.x);\n"
    "#ifdef SHADE_PROOF\n"
    "  vec3 looks = cross(dFdx(v_seen), dFdy(v_seen));\n"
    "  proof_way = (v_block & INTERIOR) != 0u ? normalize(faceforward(looks, v_seen, looks)) : normal_of(v_face & FACE_BITS);\n"
    "  proof_raw = v_light.x;\n"
    "#endif\n"
    "#else\n"
    "  float face = faces[(v_face & FACE_BITS) >> 2][v_face & 3u];\n"
    /* A slant's slope faces up and downhill alike. Another interior's share is the vertex stage's, from its
       triangle's own normal, in the bits above the facing. */
    "  if ((v_block & SLANT) != 0u) {\n"
    "    uint down = 4u - (v_block >> 21 & 4u) | v_block >> 24 & 1u;\n"
    "    face = 0.5 * (faces[0].w + faces[down >> 2][down & 3u]);\n"
    "  } else if ((v_block & INTERIOR) != 0u) {\n"
    "    face = uintBitsToFloat(v_face & ~FACE_BITS);\n"
    "  }\n"
    "#endif\n"
    "#ifdef TRIM\n"
    "  vec3 albedo = trim_colour(v_block);\n"
    "#else\n"
    "  vec3 albedo = finished(colours[min(v_block & 63u, KINDS - 1u)].rgb, v_block);\n"
    "#endif\n"
    "#ifdef CRACKS\n"
    "  albedo = cracked(albedo, footprint);\n"
    "#endif\n"
    "  vec3 lit = lit_surface(albedo, bright, open, face);\n"
    "  if (carried > 0.0) {\n"
    "    lit = lit_hue(lit, tint / most);\n"
    "  } else if (v_light.y < sky_level) {\n"
    "    vec3 hue = sky_light.rgb;\n"
    "    if (v_light.y > 0.0) {\n"
    "      hue = max(hue, vec3(pow(brightness(curve, v_light.y) / bright, 1.0 / GAMMA)));\n"
    "    }\n"
    "    lit = lit_hue(lit, hue);\n"
    "  }\n"
    "  float mark = coarse > 0 ? CHECK_COARSE : CHECK_FINE;\n"
    "  if ((v_block & INTERIOR) != 0u) {\n"
    "    mark = (v_block & SLANT) != 0u ? CHECK_SLANT + 2.0 * float(v_block >> 23 & 3u) : CHECK_SLOPE;\n"
    "  }\n"
    "#ifdef TRIM\n"
    "  mark = CHECK_TRIM;\n"
    "#endif\n"
    "  frag = vec4(fade(curve, fog, lit_checked(lit, v_seen, mark), level, v_light.x, length(v_seen)), 1.0);\n"
    "#ifdef CHECK_LIGHT\n"
    "#ifndef SHADE_PROOF\n"
    "  bool ground = mark == CHECK_SLOPE && (v_block & FACET_SURFACE) != 0u;\n"
    "  vec3 outward = cross(dFdx(v_seen), dFdy(v_seen));\n"
    "  bool leans = normalize(faceforward(outward, v_seen, outward)).y <= -1.0 / 64.0;\n"
    "  check_part.w = ground ? 1.0 + float(v_block & 63u) + (leans ? CHECK_LEANS : 0.0) : 0.0;\n"
    "#endif\n"
    "#endif\n"
    /* The way it faces, which it is walked to along, as MorkLightSample says. */
    "#ifdef TRIM\n"
    "#ifdef CHECK_LIGHT\n"
    "#ifndef SHADE_PROOF\n"
    "  check_part.xy = floor((v_normal.xz + 1.0) * CHECK_FACING + 0.5) * vec2(1.0, 2.0);\n"
    "  check_part.y += v_normal.y < 0.0 ? 1.0 : 0.0;\n"
    "#endif\n"
    "#endif\n"
    "#endif\n"
    "}\n";

/* The vertex stage's uniforms: the camera, its chunk apart from its offset in it. */
typedef struct TerrainPlacement {
    float view_proj[16];
    int32_t eye_chunk[4];
    float eye_offset[4];
} TerrainPlacement;

/* Room for a stage's source, joined at init (`versioned`, `carried_shader`). */
constexpr size_t TERRAIN_SOURCE_CAPACITY = 40960;

/* `first`, `second` and `third` as one, written into `out`, `capacity` bytes long. Null, after saying
   why on stderr, when they do not fit. */
static const char *joined(char *out, size_t capacity, const char *first, const char *second, const char *third)
{
    int written = snprintf(out, capacity, "%s%s%s", first, second, third);
    if (written < 0 || (size_t)written >= capacity) {
        fprintf(stderr, "terrain: a shader's source is past its %zu bytes\n", capacity);
        return nullptr;
    }
    return out;
}

/* Which pages a pipeline draws. */
typedef enum TerrainPipeline {
    PIPELINE_PLAIN,
    PIPELINE_CRACKED,
    PIPELINE_LADDERS,
    PIPELINE_TRIM,
    PIPELINE_CRACKED_TRIM,
} TerrainPipeline;

/* `source` after the version line and `pipeline`'s definitions (`joined`). */
static const char *versioned(char *out, size_t capacity, const char *source, TerrainPipeline pipeline)
{
    static const char *const definitions[] = {
        [PIPELINE_PLAIN] = "",
        [PIPELINE_CRACKED] = "#define CRACKS\n",
        [PIPELINE_LADDERS] = "#define LADDERS\n#define CRACKS\n",
        [PIPELINE_TRIM] = "#define TRIM\n",
        [PIPELINE_CRACKED_TRIM] = "#define TRIM\n#define CRACKS\n",
    };
    return joined(out, capacity, "#version 430\n", definitions[pipeline], source);
}

/* The pipeline of the pages `pipeline` says, and in `discards` whether its fragment stage, as
   assembled, can discard. */
static sg_pipeline make_pipeline(LightCheckShading check, TerrainPipeline pipeline, ShaderDiscards *discards)
{
    bool trim = pipeline == PIPELINE_TRIM || pipeline == PIPELINE_CRACKED_TRIM;
    bool cracks = pipeline != PIPELINE_PLAIN && pipeline != PIPELINE_TRIM;
    static const char *const names[][2] = {
        [PIPELINE_PLAIN] = { "terrain shader", "terrain pipeline" },
        [PIPELINE_CRACKED] = { "terrain cracked shader", "terrain cracked pipeline" },
        [PIPELINE_LADDERS] = { "terrain ladders shader", "terrain ladders pipeline" },
        [PIPELINE_TRIM] = { "terrain trim shader", "terrain trim pipeline" },
        [PIPELINE_CRACKED_TRIM] = { "terrain cracked trim shader", "terrain cracked trim pipeline" },
    };
    *discards = SHADER_DISCARDS_UNKNOWN;
    static char vertex[TERRAIN_SOURCE_CAPACITY];
    static char version[TERRAIN_SOURCE_CAPACITY];
    static char head[TERRAIN_SOURCE_CAPACITY];
    static char fragment[TERRAIN_SOURCE_CAPACITY];
    static char after[TERRAIN_SOURCE_CAPACITY];
    static char placed[TERRAIN_SOURCE_CAPACITY];
    static char vertex_body[TERRAIN_SOURCE_CAPACITY];
    const char *forms = joined(placed, sizeof placed, TERRAIN_VS, trim ? "" : TERRAIN_VS_FACET, trim ? "" : TERRAIN_VS_JOINED);
    const char *vertex_stage =
        forms == nullptr ? nullptr : joined(vertex_body, sizeof vertex_body, forms, trim ? TERRAIN_VS_TRIM : TERRAIN_VS_MAIN,
                                            trim ? "" : TERRAIN_VS_CORNER);
    const char *vertex_source =
        vertex_stage == nullptr ? nullptr : versioned(vertex, sizeof vertex, vertex_stage, pipeline);
    static char shaded[TERRAIN_SOURCE_CAPACITY];
    vertex_source = vertex_source == nullptr ? nullptr : daylight_vertex(shaded, sizeof shaded, &check.look, vertex_source);
    const char *head_source = versioned(version, sizeof version, TERRAIN_FS_HEAD, pipeline);
    const char *checked = head_source == nullptr ? nullptr : light_check_head(head, sizeof head, head_source, check);
    static char body[TERRAIN_SOURCE_CAPACITY];
    static char lights[TERRAIN_SOURCE_CAPACITY];
    static char rules[TERRAIN_SOURCE_CAPACITY];
    const char *ruled = joined(rules, sizeof rules, TERRAIN_FS_LOOK, TERRAIN_FS_SLANT, TERRAIN_FS_LAYERS);
    const char *lit =
        ruled == nullptr ? nullptr : joined(lights, sizeof lights, ruled, TERRAIN_FS_GROUND, TERRAIN_FS_CARRIED);
    static char paints[TERRAIN_SOURCE_CAPACITY];
    const char *painted =
        lit == nullptr ? nullptr : joined(paints, sizeof paints, lit, TERRAIN_FS_CARRIED_EACH, TERRAIN_FS_CRACKS);
    const char *stage = painted == nullptr ? nullptr : joined(body, sizeof body, painted, TERRAIN_FS_TRIM, TERRAIN_FS_MAIN);
    const char *beamed = stage == nullptr ? nullptr : beams_shader(after, sizeof after, false, stage);
    const char *source =
        checked == nullptr || beamed == nullptr ? nullptr : carried_shader(fragment, sizeof fragment, checked, beamed);
    if (vertex_source == nullptr || source == nullptr) {
        return (sg_pipeline){};
    }
    *discards = shader_discards(source);
    sg_shader_desc description = {
        .vertex_func.source = vertex_source,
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
        .label = names[pipeline][0],
    };
    if (check.look.shade) {
        description.uniform_blocks[SHADE_BLOCK] = (sg_shader_uniform_block){
            .stage = SG_SHADERSTAGE_VERTEX,
            .size = sizeof(ShadeUniforms),
            .glsl_uniforms = { SHADE_UNIFORMS },
        };
    }
    if (cracks) {
        description.uniform_blocks[CRACKS_UNIFORMS] = (sg_shader_uniform_block){
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .size = sizeof(TerrainCracks),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "crack_colour" },
                [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = MORK_CRACK_STAGES, .glsl_name = "crack_stages" },
            },
        };
        description.views[CRACKS_VIEW] = (sg_shader_view){
            .storage_buffer = {
                .stage = SG_SHADERSTAGE_FRAGMENT, .readonly = true, .glsl_binding_n = CRACKS_BINDING,
            },
        };
        description.views[CRACK_FACES_VIEW] = (sg_shader_view){
            .texture = {
                .stage = SG_SHADERSTAGE_FRAGMENT,
                .image_type = SG_IMAGETYPE_ARRAY,
                .sample_type = SG_IMAGESAMPLETYPE_FLOAT,
            },
        };
        description.samplers[0] = (sg_shader_sampler){
            .stage = SG_SHADERSTAGE_FRAGMENT, .sampler_type = SG_SAMPLERTYPE_FILTERING,
        };
        description.texture_sampler_pairs[0] = (sg_shader_texture_sampler_pair){
            .stage = SG_SHADERSTAGE_FRAGMENT, .view_slot = CRACK_FACES_VIEW, .sampler_slot = 0,
            .glsl_name = "crack_faces",
        };
    }
    if (trim) {
        description.uniform_blocks[PAINT_UNIFORMS] = (sg_shader_uniform_block){
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .size = sizeof(TerrainTrim),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = MORK_TRIM_COLOURS, .glsl_name = "trim_colours" },
            },
        };
    } else {
        description.uniform_blocks[PAINT_UNIFORMS] = (sg_shader_uniform_block){
            .stage = SG_SHADERSTAGE_FRAGMENT,
            .size = sizeof(TerrainPaint),
            .glsl_uniforms = {
                [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = MORK_BLOCK_KINDS, .glsl_name = "colours" },
                [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = MORK_BLOCK_KINDS, .glsl_name = "dirts" },
            },
        };
    }
    sg_shader shader = sg_make_shader(&description);
    /* Strictly nearer: drawn after the actors, the terrain leaves them in front where the two lie at
       one depth, and its own faces never overlap at one. In a check run the third attachment holds
       actors' row and bone, so terrain masks writes to it off without touching its shaders. */
    sg_pipeline_desc pip = {
        .shader = shader,
        .color_count = check.on ? 3 : 1,
        .colors[0].pixel_format = WORLD_COLOUR_FORMAT,
        .depth = { .pixel_format = WORLD_DEPTH_FORMAT, .compare = SG_COMPAREFUNC_LESS, .write_enabled = true },
        .sample_count = 1,
        .primitive_type = trim ? SG_PRIMITIVETYPE_TRIANGLES : SG_PRIMITIVETYPE_TRIANGLE_STRIP,
        .cull_mode = SG_CULLMODE_BACK,
        .face_winding = SG_FACEWINDING_CCW,
        .label = names[pipeline][1],
    };
    if (check.on) {
        pip.colors[1].pixel_format = LIGHT_CHECK_FORMAT;
        pip.colors[2].pixel_format = LIGHT_CHECK_PART_FORMAT;
    }
    return sg_make_pipeline(&pip);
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

static TerrainLight light_of(const MorkViewSettings *view)
{
    TerrainLight light = {
        .curve = light_curve(view, view->light_occluded),
    };
    memcpy(light.faces, view->light_faces, sizeof view->light_faces);
    return light;
}

/* The blocks' colours in linear terms, converted once, as the fragment stage lights them. */
static TerrainPaint paint_of(const MorkContent *content)
{
    TerrainPaint paint = {};
    for (size_t kind = 0; kind < MORK_BLOCK_KINDS; kind++) {
        for (size_t channel = 0; channel < 3; channel++) {
            paint.colours[kind][channel] = linear(content->block_colours[kind][channel]);
            paint.dirts[kind][channel] = linear((float)content->blocks.finish[kind].dirt_colour[channel] / 255.0f);
        }
        paint.colours[kind][3] = content->block_colours[kind][3];
        paint.dirts[kind][3] = (float)content->blocks.finish[kind].tone_percent / 100.0f;
    }
    return paint;
}

static TerrainTrim trim_of(const MorkContent *content)
{
    TerrainTrim trim = {};
    for (size_t colour = 0; colour < MORK_TRIM_COLOURS; colour++) {
        for (size_t channel = 0; channel < 3; channel++) {
            trim.colours[colour][channel] = linear(content->trim_colours[colour][channel]);
        }
    }
    return trim;
}

void terrain_recolour(TerrainRenderer *renderer, const MorkViewSettings *view, const MorkContent *content)
{
    renderer->light = light_of(view);
    renderer->paint = paint_of(content);
    renderer->trim = trim_of(content);
}

uint32_t terrain_most_pages(void)
{
    uint64_t pages = storage_block_limit() / PAGE_BYTES;
    return pages > UINT32_MAX ? UINT32_MAX : (uint32_t)pages;
}

uint32_t terrain_page_bytes(void)
{
    /* The cull's copy, and the page's entry in the list of those that changed. */
    return terrain_cull_page_bytes() + (uint32_t)sizeof(uint32_t);
}

uint32_t terrain_chunk_bytes(void)
{
    return terrain_cull_chunk_bytes();
}

/* How `look` has cracks drawn, as the fragment stage takes it. */
static TerrainCracks cracks_of(const MorkCrackLook *look)
{
    TerrainCracks cracks = {};
    for (size_t channel = 0; channel < 3; channel++) {
        cracks.colour[channel] = linear(look->colour[channel]);
    }
    for (size_t stage = 0; stage < MORK_CRACK_STAGES; stage++) {
        cracks.stages[stage][0] = look->stages[stage].opacity;
        /* Half the line, in voxels, on either side of the wall it lies on. */
        cracks.stages[stage][1] =
            0.5f * look->stages[stage].width_m * MORK_CHUNK_EDGE_VOXELS / (float)MORK_CHUNK_EDGE_METRES;
        cracks.stages[stage][2] = look->stages[stage].density;
    }
    return cracks;
}

/* Lets go the pages held, on the GPU and here. Releasing a handle never made does nothing. */
static void drop_store(TerrainRenderer *renderer)
{
    sg_view *views[] = { &renderer->quads_view,         &renderer->headers_view,      &renderer->drawn_view,
                         &renderer->cracked_drawn_view, &renderer->ladder_drawn_view, &renderer->trim_drawn_view,
                         &renderer->cracked_trim_drawn_view, &renderer->crack_grids_view };
    for (size_t i = 0; i < sizeof views / sizeof *views; i++) {
        sg_destroy_view(*views[i]);
        *views[i] = (sg_view){};
    }
    sg_buffer *buffers[TERRAIN_GPU_BUFFERS] = {
        &renderer->quads,
        &renderer->headers,
        &renderer->drawn,
        &renderer->cracked_drawn,
        &renderer->ladder_drawn,
        &renderer->trim_drawn,
        &renderer->cracked_trim_drawn,
        &renderer->crack_grids,
        &renderer->quads_staging,
        &renderer->headers_staging,
        &renderer->drawn_staging,
        &renderer->cracked_drawn_staging,
        &renderer->ladder_drawn_staging,
        &renderer->trim_drawn_staging,
        &renderer->cracked_trim_drawn_staging,
        &renderer->crack_grids_staging,
    };
    for (size_t i = 0; i < sizeof buffers / sizeof *buffers; i++) {
        sg_destroy_buffer(*buffers[i]);
        *buffers[i] = (sg_buffer){};
    }
    free(renderer->changed);
    renderer->changed = nullptr;
    terrain_cull_shutdown(&renderer->cull);
}

/* terrain_hold, but for what it holds when it fails. */
static bool make_store(TerrainRenderer *renderer, const MorkSessionSpec *session)
{
    uint32_t page_count = session->mesh_pages;
    size_t quad_bytes = (size_t)page_count * PAGE_BYTES;
    uint64_t limit = storage_block_limit();
    if (quad_bytes > limit) {
        fprintf(stderr, "terrain: the GPU reads storage buffers of at most %llu bytes, short of the %zu of %u pages\n",
                (unsigned long long)limit, quad_bytes, (unsigned)page_count);
        return false;
    }
    size_t drawn_bytes = (size_t)page_count * LISTED_BYTES;
    renderer->changed = malloc((size_t)page_count * sizeof *renderer->changed);
    if (renderer->changed == nullptr) {
        fprintf(stderr, "terrain: no memory for the list of changed pages\n");
        return false;
    }
    if (!terrain_cull_init(&renderer->cull, page_count, session->resident_chunks)) {
        return false;
    }
    size_t header_bytes = (size_t)page_count * HEADER_BYTES;
    if (!clear_gpu_errors()) {
        fprintf(stderr, "terrain: the GPU context is lost or stays in error\n");
        return false;
    }
    renderer->quads = make_storage(quad_bytes, "terrain quads");
    renderer->headers = make_storage(header_bytes, "terrain page headers");
    renderer->drawn = make_storage(drawn_bytes, "terrain drawn runs");
    renderer->ladder_drawn = make_storage(drawn_bytes, "terrain drawn ladder runs");
    renderer->trim_drawn = make_storage(drawn_bytes, "terrain drawn trim runs");
    renderer->cracked_trim_drawn = make_storage(drawn_bytes, "terrain drawn cracked trim runs");
    renderer->cracked_drawn = make_storage(drawn_bytes, "terrain drawn cracked runs");
    renderer->crack_grids = make_storage(GRIDS_BYTES, "terrain crack grids");
    renderer->quads_staging = make_staging(quad_bytes, "terrain quads staging");
    renderer->headers_staging = make_staging(header_bytes, "terrain page headers staging");
    renderer->drawn_staging = make_staging(drawn_bytes, "terrain drawn runs staging");
    renderer->ladder_drawn_staging = make_staging(drawn_bytes, "terrain drawn ladder runs staging");
    renderer->trim_drawn_staging = make_staging(drawn_bytes, "terrain drawn trim runs staging");
    renderer->cracked_trim_drawn_staging = make_staging(drawn_bytes, "terrain drawn cracked trim runs staging");
    renderer->cracked_drawn_staging = make_staging(drawn_bytes, "terrain drawn cracked runs staging");
    renderer->crack_grids_staging = make_staging(GRIDS_BYTES, "terrain crack grids staging");
    /* A buffer just made holds nothing told: the next upload copies every grid, the empty one too. */
    renderer->grids_fresh = true;
    renderer->quads_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = renderer->quads });
    renderer->headers_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = renderer->headers });
    renderer->drawn_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = renderer->drawn });
    renderer->ladder_drawn_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = renderer->ladder_drawn });
    renderer->trim_drawn_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = renderer->trim_drawn });
    renderer->cracked_trim_drawn_view =
        sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = renderer->cracked_trim_drawn });
    renderer->cracked_drawn_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = renderer->cracked_drawn });
    renderer->crack_grids_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = renderer->crack_grids });
    if (gpu_ran_out()) {
        fprintf(stderr, "terrain: the GPU has no memory for %u pages, or its context is lost\n",
                (unsigned)page_count);
        return false;
    }
    const sg_buffer buffers[TERRAIN_GPU_BUFFERS] = {
        renderer->quads,
        renderer->headers,
        renderer->drawn,
        renderer->cracked_drawn,
        renderer->ladder_drawn,
        renderer->trim_drawn,
        renderer->cracked_trim_drawn,
        renderer->crack_grids,
        renderer->quads_staging,
        renderer->headers_staging,
        renderer->drawn_staging,
        renderer->cracked_drawn_staging,
        renderer->ladder_drawn_staging,
        renderer->trim_drawn_staging,
        renderer->cracked_trim_drawn_staging,
        renderer->crack_grids_staging,
    };
    for (size_t i = 0; i < sizeof buffers / sizeof *buffers; i++) {
        if (sg_query_buffer_state(buffers[i]) != SG_RESOURCESTATE_VALID) {
            fprintf(stderr, "terrain: the GPU refused a buffer for %u pages\n", (unsigned)page_count);
            return false;
        }
    }
    return true;
}

bool terrain_hold(TerrainRenderer *renderer, const MorkSessionSpec *session, uint64_t *gpu_bytes)
{
    drop_store(renderer);
    if (!make_store(renderer, session)) {
        drop_store(renderer);
        return false;
    }
    *gpu_bytes = (uint64_t)session->mesh_pages * GPU_PAGE_BYTES + GPU_GRIDS_BYTES;
    return true;
}

/* Makes the cracks' lines, at the densities of the look taken, and what reads them. False, after
   saying why on stderr, when the memory or the GPU cannot hold them. */
static bool make_crack_faces(TerrainRenderer *renderer)
{
    uint8_t *texels = malloc(CRACK_PATTERN_BYTES);
    if (texels == nullptr) {
        fprintf(stderr, "terrain: no memory for the cracks' lines\n");
        return false;
    }
    float density[MORK_CRACK_STAGES];
    for (size_t stage = 0; stage < MORK_CRACK_STAGES; stage++) {
        density[stage] = renderer->crack_look.stages[stage][2];
    }
    crack_pattern_make(texels, density);
    renderer->crack_faces = sg_make_image(&(sg_image_desc){
        .type = SG_IMAGETYPE_ARRAY,
        .width = CRACK_TEXELS,
        .height = CRACK_TEXELS,
        .num_slices = CRACK_LAYERS,
        .pixel_format = SG_PIXELFORMAT_RGBA8,
        .data = { .ptr = texels, .size = CRACK_PATTERN_BYTES },
        .label = "terrain crack faces",
    });
    free(texels);
    renderer->crack_faces_view = sg_make_view(&(sg_view_desc){ .texture.image = renderer->crack_faces });
    renderer->crack_sampler = sg_make_sampler(&(sg_sampler_desc){
        .min_filter = SG_FILTER_LINEAR,
        .mag_filter = SG_FILTER_LINEAR,
        .wrap_u = SG_WRAP_CLAMP_TO_EDGE,
        .wrap_v = SG_WRAP_CLAMP_TO_EDGE,
    });
    /* Under GL, sokol's state does not tell what the driver refused. */
    if (gpu_ran_out() || sg_query_image_state(renderer->crack_faces) != SG_RESOURCESTATE_VALID
        || sg_query_view_state(renderer->crack_faces_view) != SG_RESOURCESTATE_VALID
        || sg_query_sampler_state(renderer->crack_sampler) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "terrain: the GPU refused the cracks' lines\n");
        return false;
    }
    return true;
}

bool terrain_init(TerrainRenderer *renderer, const MorkViewSettings *view, const MorkContent *content,
                  const MorkCrackLook *cracks, LightCheckShading check)
{
    memset(renderer, 0, sizeof *renderer);
    renderer->light = light_of(view);
    renderer->paint = paint_of(content);
    renderer->trim = trim_of(content);
    renderer->crack_look = cracks_of(cracks);
    ShaderDiscards discards, cracked_discards, ladders_discard, trim_discards, cracked_trim_discards;
    renderer->pipeline = make_pipeline(check, PIPELINE_PLAIN, &discards);
    renderer->cracked_pipeline = make_pipeline(check, PIPELINE_CRACKED, &cracked_discards);
    renderer->ladder_pipeline = make_pipeline(check, PIPELINE_LADDERS, &ladders_discard);
    renderer->trim_pipeline = make_pipeline(check, PIPELINE_TRIM, &trim_discards);
    renderer->cracked_trim_pipeline = make_pipeline(check, PIPELINE_CRACKED_TRIM, &cracked_trim_discards);
    if (sg_query_pipeline_state(renderer->pipeline) != SG_RESOURCESTATE_VALID
        || sg_query_pipeline_state(renderer->cracked_pipeline) != SG_RESOURCESTATE_VALID
        || sg_query_pipeline_state(renderer->ladder_pipeline) != SG_RESOURCESTATE_VALID
        || sg_query_pipeline_state(renderer->trim_pipeline) != SG_RESOURCESTATE_VALID
        || sg_query_pipeline_state(renderer->cracked_trim_pipeline) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "terrain: the GPU refused a pipeline\n");
        return false;
    }
    /* What the split is for: only the ladders' pipeline cuts its faces with a discard, which costs
       every fragment a pipeline draws (the comment above TERRAIN_VS). */
    if (discards != SHADER_DISCARDS_NEVER || cracked_discards != SHADER_DISCARDS_NEVER
        || trim_discards != SHADER_DISCARDS_NEVER || cracked_trim_discards != SHADER_DISCARDS_NEVER) {
        fprintf(stderr, "terrain: the terrain's fragment stage may discard\n");
        return false;
    }
    if (ladders_discard != SHADER_DISCARDS) {
        fprintf(stderr, "terrain: the ladders' fragment stage does not cut their faces\n");
        return false;
    }
    return make_crack_faces(renderer);
}

void terrain_shutdown(TerrainRenderer *renderer)
{
    /* sg_shutdown releases every GPU resource; nothing outlives it. */
    free(renderer->changed);
    terrain_cull_shutdown(&renderer->cull);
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

/* Whether the grid `now` differs from `sent`, the one last copied, which it becomes; `fresh` takes it whatever
   `sent` holds. */
static bool take_grid(uint32_t *restrict sent, const uint32_t *restrict now, bool fresh)
{
    bool differs = fresh;
    for (size_t word = 0; word < MORK_CRACK_GRID_WORDS; word++) {
        differs |= sent[word] != now[word];
        sent[word] = now[word];
    }
    return differs;
}

/* Takes the cracks to draw from the core: the chunks that have any for the cull, and to the GPU
   each grid that is not as it was last copied. */
static bool upload_cracks(TerrainRenderer *renderer, MorkCore *core)
{
    MorkCrackGrids *cracks = &renderer->cracks;
    MorkResult got = mork_core_crack_grids(core, cracks);
    if (got != MorkResult_Ok) {
        fprintf(stderr, "terrain: the core gave an error for its cracks (result %u)\n", (unsigned)got);
        return false;
    }
    if (cracks->chunk_count > MORK_CRACKED_CHUNKS) {
        fprintf(stderr, "terrain: the core listed %u cracked chunks, more than it may\n", (unsigned)cracks->chunk_count);
        return false;
    }
    terrain_cull_crack(&renderer->cull, cracks->chunks, cracks->chunk_count);
    /* The empty grid and the chunks'; a buffer just made takes them all. */
    uint32_t count = renderer->grids_fresh ? MORK_CRACK_GRIDS : cracks->chunk_count + 1;
    bool changed[MORK_CRACK_GRIDS] = {};
    for (uint32_t grid = 0; grid < count; grid++) {
        changed[grid] = take_grid(renderer->grids_sent[grid], cracks->grids[grid], renderer->grids_fresh);
        if (changed[grid]) {
            write_staging(renderer->crack_grids_staging, cracks->grids, grid * GRID_BYTES, GRID_BYTES);
        }
    }
    for (uint32_t grid = 0; grid < count; grid++) {
        if (changed[grid]) {
            copy_staged(renderer->crack_grids_staging, renderer->crack_grids, grid * GRID_BYTES, GRID_BYTES);
        }
    }
    renderer->grids_fresh = false;
    return true;
}

bool terrain_upload(TerrainRenderer *renderer, MorkCore *core)
{
    MorkTerrain terrain = {};
    MorkResult got = mork_core_terrain(core, &terrain);
    if (got != MorkResult_Ok) {
        fprintf(stderr, "terrain: the core gave an error for its pages (result %u)\n", (unsigned)got);
        return false;
    }
    /* Kept for culling, which goes on once the session, and its pages, are gone; first, as it
       checks the counts the copies below rest on. */
    if (!terrain_cull_take(&renderer->cull, &terrain)) {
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
    }
    for (uint32_t first = 0, end = 0; first < count; first = end) {
        end = run_end(renderer->changed, count, first);
        uint32_t page = renderer->changed[first], pages = end - first;
        copy_staged(renderer->quads_staging, renderer->quads, page * PAGE_BYTES, pages * PAGE_BYTES);
        copy_staged(renderer->headers_staging, renderer->headers, page * HEADER_BYTES, pages * HEADER_BYTES);
    }
    MorkResult taken = mork_core_terrain_taken(core);
    if (taken != MorkResult_Ok) {
        fprintf(stderr, "terrain: the core gave an error for the pages' taking (result %u)\n", (unsigned)taken);
        return false;
    }
    return upload_cracks(renderer, core);
}

/* Copies the `count` runs of `runs` to `drawn` through `staging`. */
static void upload_runs(sg_buffer staging, sg_buffer drawn, const uint32_t *runs, uint32_t count)
{
    size_t bytes = (size_t)count * sizeof *runs;
    if (bytes > 0) {
        write_staging(staging, runs, 0, bytes);
        copy_staged(staging, drawn, 0, bytes);
    }
}

void terrain_cull(TerrainRenderer *renderer, const Camera *camera, float aspect)
{
    renderer->culled_for = *camera;
    renderer->culled_aspect = aspect;
    /* No pages are held before the first session: there is nothing to cull, and so nothing is drawn. */
    if (renderer->cull.page_count == 0) {
        return;
    }
    terrain_cull_list(&renderer->cull, camera, aspect);
    /* Every write to a staging buffer comes before its first copy in the frame; each list has its own. */
    upload_runs(renderer->drawn_staging, renderer->drawn, renderer->cull.drawn_runs, renderer->cull.drawn_count);
    upload_runs(renderer->cracked_drawn_staging, renderer->cracked_drawn, renderer->cull.cracked_runs,
                renderer->cull.cracked_count);
    upload_runs(renderer->ladder_drawn_staging, renderer->ladder_drawn, renderer->cull.ladder_runs,
                renderer->cull.ladder_count);
    upload_runs(renderer->trim_drawn_staging, renderer->trim_drawn, renderer->cull.trim_runs,
                renderer->cull.trim_count);
    upload_runs(renderer->cracked_trim_drawn_staging, renderer->cracked_trim_drawn, renderer->cull.cracked_trim_runs,
                renderer->cull.cracked_trim_count);
}

static uint32_t fewer(uint32_t a, uint32_t b)
{
    return a < b ? a : b;
}

static uint32_t greater(uint32_t a, uint32_t b)
{
    return a > b ? a : b;
}

void terrain_cracked_count(TerrainCrackedSpread *spread, TerrainCracked drawn)
{
    if (spread->frames++ == 0) {
        spread->fewest = spread->most = drawn;
        return;
    }
    spread->fewest = (TerrainCracked){ fewer(spread->fewest.runs, drawn.runs), fewer(spread->fewest.chunks, drawn.chunks),
                                       fewer(spread->fewest.cracks, drawn.cracks) };
    spread->most = (TerrainCracked){ greater(spread->most.runs, drawn.runs), greater(spread->most.chunks, drawn.chunks),
                                     greater(spread->most.cracks, drawn.cracks) };
}

void terrain_cracked_report(const TerrainCrackedSpread *spread)
{
    if (spread->frames == 0) {
        return;
    }
    printf("cracks: %" PRIu32 " to %" PRIu32 " runs, %" PRIu32 " to %" PRIu32 " chunks, %" PRIu32 " to %" PRIu32
           " cracks drawn over %" PRIu64 " frames\n",
           spread->fewest.runs, spread->most.runs, spread->fewest.chunks, spread->most.chunks, spread->fewest.cracks,
           spread->most.cracks, spread->frames);
    fflush(stdout);
}

bool terrain_culled_for(const TerrainRenderer *renderer, const Camera *camera, float aspect)
{
    return camera_same(&renderer->culled_for, camera) && renderer->culled_aspect == aspect;
}

TerrainCracked terrain_draw(const TerrainRenderer *renderer, const Camera *camera, float aspect,
                            const SkyUniforms *sky, const CarriedLights *carried, const CarriedUniforms *seen,
                            const BeamLights *beams, const BeamUniforms *beamed, const ShadeUniforms *shade)
{
    /* The grids' cracks whatever is listed: a ladder's is drawn with no cracked run. */
    TerrainCracked drawn = { .cracks = renderer->cracks.cracks };
    TerrainPlacement placement = {
        .eye_chunk = { camera->eye.chunk[0], camera->eye.chunk[1], camera->eye.chunk[2] },
        .eye_offset = { camera->eye.offset[0], camera->eye.offset[1], camera->eye.offset[2] },
    };
    camera_view_projection(camera, aspect, placement.view_proj);
    /* The trim first: a slate or a board covers the block it hangs on, whose face behind it a beam's
       walk would else light for nothing. Of the trim and of the blocks, the chunks with cracks first:
       a cracked wall is mostly near, and hides what lies behind it before that is shaded. The ladders
       last, so that their cut fragments are shaded only where nothing nearer hides them. */
    const struct {
        sg_pipeline pipeline;
        sg_view drawn;
        uint32_t runs;
        bool cracks;
        bool trim;
    } passes[] = {
        { renderer->cracked_trim_pipeline, renderer->cracked_trim_drawn_view, renderer->cull.cracked_trim_count, true,
          true },
        { renderer->trim_pipeline, renderer->trim_drawn_view, renderer->cull.trim_count, false, true },
        { renderer->cracked_pipeline, renderer->cracked_drawn_view, renderer->cull.cracked_count, true, false },
        { renderer->pipeline, renderer->drawn_view, renderer->cull.drawn_count, false, false },
        { renderer->ladder_pipeline, renderer->ladder_drawn_view, renderer->cull.ladder_count, true, false },
    };
    for (size_t pass = 0; pass < sizeof passes / sizeof *passes; pass++) {
        if (passes[pass].runs == 0) {
            continue;
        }
        sg_apply_pipeline(passes[pass].pipeline);
        sg_bindings bindings = {
            .views = { renderer->quads_view, renderer->headers_view, passes[pass].drawn, carried->grids_view,
                       beams->boxes_view },
        };
        if (passes[pass].cracks) {
            bindings.views[CRACKS_VIEW] = renderer->crack_grids_view;
            bindings.views[CRACK_FACES_VIEW] = renderer->crack_faces_view;
            bindings.samplers[0] = renderer->crack_sampler;
        }
        sg_apply_bindings(&bindings);
        sg_apply_uniforms(0, &SG_RANGE(placement));
        sg_apply_uniforms(1, &SG_RANGE(renderer->light));
        sg_apply_uniforms(2, &(sg_range){ sky, sizeof *sky });
        sg_apply_uniforms(3, &(sg_range){ seen, sizeof *seen });
        sg_apply_uniforms(4, &(sg_range){ beamed, sizeof *beamed });
        if (shade != nullptr) {
            sg_apply_uniforms(SHADE_BLOCK, &(sg_range){ shade, sizeof *shade });
        }
        if (passes[pass].cracks) {
            sg_apply_uniforms(CRACKS_UNIFORMS, &SG_RANGE(renderer->crack_look));
        }
        sg_apply_uniforms(PAINT_UNIFORMS, passes[pass].trim ? &SG_RANGE(renderer->trim) : &SG_RANGE(renderer->paint));
        sg_draw(0, passes[pass].trim ? TRIM_VERTICES : QUAD_VERTICES, (int)(passes[pass].runs * MORK_RUN_QUADS));
    }
    drawn.runs = renderer->cull.cracked_count + renderer->cull.cracked_trim_count;
    if (drawn.runs > 0) {
        drawn.chunks = renderer->cull.cracked_listed;
    }
    return drawn;
}
