#include "terrain.h"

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

static_assert(CARRIED_BINDING < GL_NEEDS_BINDINGS && BEAMS_BINDING < GL_NEEDS_BINDINGS,
              "gl_needs.h asks for every storage binding the shaders name");
constexpr size_t PAGE_BYTES = (size_t)MORK_PAGE_QUADS * MORK_QUAD_WORDS * sizeof(uint32_t);
constexpr size_t HEADER_BYTES = TERRAIN_HEADER_INTS * sizeof(int32_t);
/* A page's runs in one of the two lists drawn. */
constexpr size_t LISTED_BYTES = TERRAIN_PAGE_RUNS * sizeof(uint32_t);
/* A page on the GPU: in its storage buffers, and in their staging buffers, which sokol gives a slot for each
   frame in flight. */
constexpr size_t GPU_PAGE_BYTES = (PAGE_BYTES + HEADER_BYTES + 2 * LISTED_BYTES) * (1 + SG_NUM_INFLIGHT_FRAMES);
static_assert((uint64_t)MORK_MAX_MESH_PAGES * GPU_PAGE_BYTES <= (uint64_t)1 << 30,
              "the largest store fits the GPU budget of 1 GiB (D-CBCY4M2MH23FPM7A)");
/* A quad is an instance of a strip of two triangles: the instance names the quad and the vertex its
   corner, so the vertex stage runs once a corner. What terrain costs the GPU is how often that
   stage runs (L-GD2FKL5WRNUN7H5R). */
constexpr int QUAD_VERTICES = 4;
static_assert(MORK_CHUNK_EDGE_VOXELS % 2 == 0, "the ladders' cut tells a voxel by its parity across chunks");

/* The header's constants, spelled into the shaders' source. */
#define GLSL_TEXT(x) #x
#define GLSL_VALUE(x) GLSL_TEXT(x)

/* Content's shade by facing, which both stages read: one uniform of the program, which the fragment
   stage's block uploads. */
#define FACES_GLSL "uniform vec4 faces[2];\n"

/* The stages' sources are one source built twice: for the pages of ladders' faces (MORK_PAGE_LADDERS)
   with LADDERS defined, which draws a panel off its wall and cuts its rails and rungs out with a
   `discard`, and for every other page without, which can never discard. A fragment stage that can
   discard keeps the GPU from writing depth before it shades, for every fragment it draws: drawn in
   one pipeline with the ladders, all terrain cost 11 to 16 % more at p99 on the reference machine
   with no ladder in sight. Each source follows its version line (`versioned`). */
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
    /* The block, above it the steps coarser than every voxel the quad was meshed at, and at bit 24 on
       a ladder's RUNGS_ALONG_Z, joined sides and parity, so that no varying is added. */
    "flat out uint v_block;\n"
    "flat out uint v_face;\n";
/* The vertex stage past its declarations, joined to them at init, each within the longest string C
   promises to take. */
static const char *const TERRAIN_VS_MAIN =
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
    "  uint face = look >> 28 & 7u;\n"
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
       derivatives are not. */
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
    "        float share = dot(n * n, vec3(n.x > 0.0 ? faces[0].y : faces[0].x, faces[0].w, n.z > 0.0 ? faces[1].y : faces[1].x)) / dot(n, n);\n"
    "        v_face = floatBitsToUint(share) & ~FACE_BITS | face;\n"
    "      }\n"
    "    }\n"
    "    height = float(shape >> 4 & 15u) + float(look >> 7u * k & RISE_BITS) / RISE_ONE;\n"
    "  }\n"
    "#endif\n"
    "  uint size = 1u << level;\n"
    /* The quad lies on the side of its voxel, or coarse cell, that its face points to. */
    "  uvec3 corner = uvec3(shape & 15u, shape >> 4 & 15u, shape >> 8 & 15u);\n"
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
    /* The bits of `v_face` that hold the facing; an interior's shade lies above them. */
    "const uint FACE_BITS = 7u;\n"
    /* A slope's bit of `v_block` that says the triangle is inside its voxel. */
    "const uint INTERIOR = 1u << 28u;\n"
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
    /* The steps coarser than every voxel a quad of `v_block` `block` was meshed at. */
    "int coarse_of(uint block) {\n"
    "  return int(block >> 16 & 3u);\n"
    "}\n"
    /* The outward normal of a face of `face`: its axis, then its side. */
    "vec3 normal_of(uint face) {\n"
    "  vec3 normal = vec3(0.0);\n"
    "  normal[face >> 1] = (face & 1u) == 1u ? 1.0 : -1.0;\n"
    "  return normal;\n"
    "}\n"
    SKY_GLSL;
/* The fragment stage past the beams' and carried lights' declarations, in two parts joined at init,
   each within the longest string C promises to take. */
static const char *const TERRAIN_FS_CARRIED =
    "uniform vec4 fog;\n"
    "uniform vec4 curve;\n"
    FACES_GLSL
    "uniform vec4 colours[KINDS];\n"
    "layout(location = 0) out vec4 frag;\n"
    /* The carried lights' brightest level at the face, their colours gathered into `tint` and `most`. */
    "float carried_light(inout vec3 tint, inout float most) {\n"
    "  uint axis = (v_face & FACE_BITS) >> 1;\n"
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
    "  int coarse = coarse_of(v_block);\n"
    "  int edge = 1 << coarse;\n"
    /* The voxel in front of the face's square the point is in, and how far across the square it is:
       a square of every voxel blends its four corners from the nine voxels in front around it. */
    "  vec3 r = p + out_of;\n"
    /* An interior is lit from the layer of its own voxel: the square is that voxel's. */
    "  if ((v_block & INTERIOR) != 0u) {\n"
    "    r = held_inside(p, v_block);\n"
    "  }\n"
    "  ivec3 square = ivec3(floor(r));\n"
    "  float gu = r[ua] - float(square[ua]), gv = r[va] - float(square[va]);\n"
    "  ivec3 du = ivec3(0), dv = ivec3(0);\n"
    "  du[ua] = 1;\n"
    "  dv[va] = 1;\n"
    /* The nine voxels go from `lowest`, three along each side of the square. Three in a row meet two
       blocks, the middle one in the second when the row starts odd; the first and the third are at one
       place in theirs. */
    "  ivec3 lowest = square - du - dv;\n"
    "  bool odd_u = (lowest[ua] & 1) == 1, odd_v = (lowest[va] & 1) == 1;\n"
    "  int s00 = carried_shift(lowest), s10 = carried_shift(lowest + du);\n"
    "  int s01 = carried_shift(lowest + dv), s11 = carried_shift(lowest + du + dv);\n"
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
    "      ivec3 at = (lowest >> 1) - (corner >> 1);\n"
    "      uint w00 = carried_block(i, at), w10 = carried_block(i, at + du);\n"
    "      uint w01 = carried_block(i, at + dv), w11 = carried_block(i, at + du + dv);\n"
    "      float m0 = carried_level(w00, s00), m1 = carried_level(odd_u ? w10 : w00, s10);\n"
    "      float m2 = carried_level(w10, s00), m3 = carried_level(odd_v ? w01 : w00, s01);\n"
    "      float m4 = carried_level(odd_v ? (odd_u ? w11 : w01) : (odd_u ? w10 : w00), s11);\n"
    "      float m5 = carried_level(odd_v ? w11 : w10, s01), m6 = carried_level(w01, s00);\n"
    "      float m7 = carried_level(odd_u ? w11 : w01, s10), m8 = carried_level(w11, s00);\n"
    "      float c00 = max(max(m0, m1), max(m3, m4)), c10 = max(max(m1, m2), max(m4, m5));\n"
    "      float c01 = max(max(m3, m4), max(m6, m7)), c11 = max(max(m4, m5), max(m7, m8));\n"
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
    "}\n";

static const char *const TERRAIN_FS_MAIN =
    "void main() {\n"
    "#ifdef LADDERS\n"
    "  if (cut(v_seen / VOXEL_METRES + carried_eye.xyz, v_block, v_face)) {\n"
    "    discard;\n"
    "  }\n"
    "#endif\n"
    "  int coarse = coarse_of(v_block);\n"
    "  float sky_level = sky_lit(v_light.x);\n"
    "  vec3 tint = vec3(0.0);\n"
    "  float most = 0.0;\n"
    "  float carried = carried_count.x > 0 ? carried_light(tint, most) : 0.0;\n"
    "  if (beam_count.x > 0) {\n"
    "    vec3 p = v_seen / VOXEL_METRES + carried_eye.xyz;\n"
    "    vec3 normal = normal_of(v_face & FACE_BITS);\n"
    /* An interior's walk ends at the point itself, with no nudge out of a face. */
    "    if ((v_block & INTERIOR) != 0u) {\n"
    "      normal = vec3(0.0);\n"
    "    }\n"
    "    carried = max(carried, beam_light(p, normal, coarse > 0, curve, tint, most));\n"
    "  }\n"
    "  float level = max(max(sky_level, v_light.y), carried);\n"
    "  float bright = brightness(curve, level);\n"
    "  float open = mix(curve.y, 1.0, v_light.z / OPEN);\n"
    "  float face = faces[(v_face & FACE_BITS) >> 2][v_face & 3u];\n"
    /* An interior's share is the vertex stage's, from its triangle's own normal, in the bits above
       the facing. */
    "  if ((v_block & INTERIOR) != 0u) {\n"
    "    face = uintBitsToFloat(v_face & ~FACE_BITS);\n"
    "  }\n"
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
    "  frag = vec4(fade(curve, fog, lit_checked(lit, v_seen, (v_block & INTERIOR) != 0u ? CHECK_SLOPE : coarse > 0 ? CHECK_COARSE : CHECK_FINE), level, v_light.x, length(v_seen)), 1.0);\n"
    "}\n";

/* The vertex stage's uniforms: the camera, its chunk apart from its offset in it. */
typedef struct TerrainPlacement {
    float view_proj[16];
    int32_t eye_chunk[4];
    float eye_offset[4];
} TerrainPlacement;

/* Room for a stage's source, joined at init (`versioned`, `carried_shader`). */
constexpr size_t TERRAIN_SOURCE_CAPACITY = 16384;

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

/* `source` after the version line and, for the ladders' pipeline, LADDERS' definition (`joined`). */
static const char *versioned(char *out, size_t capacity, const char *source, bool ladders)
{
    return joined(out, capacity, "#version 430\n", ladders ? "#define LADDERS\n" : "", source);
}

/* The pipeline of the pages of ladders' faces when `ladders` is set, else of every other page, and
   in `discards` whether its fragment stage, as assembled, can discard. */
static sg_pipeline make_pipeline(LightCheckShading check, bool ladders, ShaderDiscards *discards)
{
    *discards = SHADER_DISCARDS_UNKNOWN;
    static char vertex[TERRAIN_SOURCE_CAPACITY];
    static char version[TERRAIN_SOURCE_CAPACITY];
    static char head[TERRAIN_SOURCE_CAPACITY];
    static char fragment[TERRAIN_SOURCE_CAPACITY];
    static char after[TERRAIN_SOURCE_CAPACITY];
    static char vertex_body[TERRAIN_SOURCE_CAPACITY];
    const char *vertex_stage = joined(vertex_body, sizeof vertex_body, TERRAIN_VS, TERRAIN_VS_MAIN, "");
    const char *vertex_source = vertex_stage == nullptr ? nullptr : versioned(vertex, sizeof vertex, vertex_stage, ladders);
    const char *head_source = versioned(version, sizeof version, TERRAIN_FS_HEAD, ladders);
    const char *checked = head_source == nullptr ? nullptr : light_check_head(head, sizeof head, head_source, check);
    static char body[TERRAIN_SOURCE_CAPACITY];
    const char *stage = joined(body, sizeof body, TERRAIN_FS_CARRIED, TERRAIN_FS_MAIN, "");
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
        .label = ladders ? "terrain ladders shader" : "terrain shader",
    };
    sg_shader shader = sg_make_shader(&description);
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
        .label = ladders ? "terrain ladders pipeline" : "terrain pipeline",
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

uint32_t terrain_most_pages(void)
{
    uint64_t pages = storage_block_limit() / PAGE_BYTES;
    return pages > UINT32_MAX ? UINT32_MAX : (uint32_t)pages;
}

uint32_t terrain_page_bytes(void)
{
    /* The cull's copy, the page's entry in the list of those that changed, and its recorded level. */
    return terrain_cull_page_bytes() + (uint32_t)sizeof(uint32_t) + (uint32_t)sizeof(uint8_t);
}

uint32_t terrain_chunk_bytes(void)
{
    return terrain_cull_chunk_bytes();
}

/* Lets go the pages held, on the GPU and here. Releasing a handle never made does nothing. */
static void drop_store(TerrainRenderer *renderer)
{
    sg_view *views[] = { &renderer->quads_view, &renderer->headers_view, &renderer->drawn_view,
                         &renderer->ladder_drawn_view };
    for (size_t i = 0; i < sizeof views / sizeof *views; i++) {
        sg_destroy_view(*views[i]);
        *views[i] = (sg_view){};
    }
    sg_buffer *buffers[TERRAIN_GPU_BUFFERS] = {
        &renderer->quads,         &renderer->headers,         &renderer->drawn,         &renderer->ladder_drawn,
        &renderer->quads_staging, &renderer->headers_staging, &renderer->drawn_staging, &renderer->ladder_drawn_staging,
    };
    for (size_t i = 0; i < sizeof buffers / sizeof *buffers; i++) {
        sg_destroy_buffer(*buffers[i]);
        *buffers[i] = (sg_buffer){};
    }
    free(renderer->changed);
    renderer->changed = nullptr;
    free(renderer->page_levels);
    renderer->page_levels = nullptr;
    renderer->last_dirty_pages = 0;
    renderer->last_upload_bytes = 0;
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
    renderer->page_levels = calloc((size_t)page_count, sizeof *renderer->page_levels);
    if (renderer->changed == nullptr || renderer->page_levels == nullptr) {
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
    renderer->quads_staging = make_staging(quad_bytes, "terrain quads staging");
    renderer->headers_staging = make_staging(header_bytes, "terrain page headers staging");
    renderer->drawn_staging = make_staging(drawn_bytes, "terrain drawn runs staging");
    renderer->ladder_drawn_staging = make_staging(drawn_bytes, "terrain drawn ladder runs staging");
    renderer->quads_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = renderer->quads });
    renderer->headers_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = renderer->headers });
    renderer->drawn_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = renderer->drawn });
    renderer->ladder_drawn_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = renderer->ladder_drawn });
    if (gpu_ran_out()) {
        fprintf(stderr, "terrain: the GPU has no memory for %u pages, or its context is lost\n",
                (unsigned)page_count);
        return false;
    }
    const sg_buffer buffers[TERRAIN_GPU_BUFFERS] = {
        renderer->quads,         renderer->headers,         renderer->drawn,         renderer->ladder_drawn,
        renderer->quads_staging, renderer->headers_staging, renderer->drawn_staging, renderer->ladder_drawn_staging,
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
    *gpu_bytes = (uint64_t)session->mesh_pages * GPU_PAGE_BYTES;
    return true;
}

bool terrain_init(TerrainRenderer *renderer, const MorkViewSettings *view, const MorkContent *content,
                  LightCheckShading check)
{
    memset(renderer, 0, sizeof *renderer);
    renderer->light = light_of(view, content);
    ShaderDiscards discards, ladders_discard;
    renderer->pipeline = make_pipeline(check, false, &discards);
    renderer->ladder_pipeline = make_pipeline(check, true, &ladders_discard);
    if (sg_query_pipeline_state(renderer->pipeline) != SG_RESOURCESTATE_VALID
        || sg_query_pipeline_state(renderer->ladder_pipeline) != SG_RESOURCESTATE_VALID) {
        fprintf(stderr, "terrain: the GPU refused a pipeline\n");
        return false;
    }
    /* What the split is for: only the ladders' pipeline cuts its faces with a discard, which costs
       every fragment a pipeline draws (the comment above TERRAIN_VS). */
    if (discards != SHADER_DISCARDS_NEVER) {
        fprintf(stderr, "terrain: the terrain's fragment stage may discard\n");
        return false;
    }
    if (ladders_discard != SHADER_DISCARDS) {
        fprintf(stderr, "terrain: the ladders' fragment stage does not cut their faces\n");
        return false;
    }
    return true;
}

void terrain_shutdown(TerrainRenderer *renderer)
{
    /* sg_shutdown releases every GPU resource; nothing outlives it. */
    free(renderer->changed);
    free(renderer->page_levels);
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
    renderer->last_dirty_pages = count;
    renderer->last_upload_bytes = (uint64_t)count * (PAGE_BYTES + HEADER_BYTES);
    if (count > 0) {
        uint32_t count_mask = (1u << MORK_PAGE_COUNT_BITS) - 1u;
        for (uint32_t at = 0; at < count; at++) {
            uint32_t page = terrain.dirty[at];
            uint32_t word = (uint32_t)terrain.page_headers[(size_t)page * TERRAIN_HEADER_INTS + 3];
            uint32_t page_quads = word & count_mask;
            uint8_t lvl = 0;
            if (page_quads > 0) {
                uint32_t look = terrain.pages[(size_t)page * MORK_PAGE_QUADS * MORK_QUAD_WORDS + 1];
                if ((look & (1u << 31)) == 0 && (look & (1u << 2)) == 0) {
                    uint32_t raw = look & 3u;
                    lvl = raw <= 2u ? (uint8_t)raw : 0u;
                }
            }
            renderer->page_levels[page] = lvl;
        }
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
    return true;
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
    upload_runs(renderer->ladder_drawn_staging, renderer->ladder_drawn, renderer->cull.ladder_runs,
                renderer->cull.ladder_count);
}

bool terrain_culled_for(const TerrainRenderer *renderer, const Camera *camera, float aspect)
{
    return camera_same(&renderer->culled_for, camera) && renderer->culled_aspect == aspect;
}

void terrain_draw(const TerrainRenderer *renderer, const Camera *camera, float aspect, const SkyUniforms *sky,
                  const CarriedLights *carried, const CarriedUniforms *seen, const BeamLights *beams,
                  const BeamUniforms *beamed)
{
    TerrainPlacement placement = {
        .eye_chunk = { camera->eye.chunk[0], camera->eye.chunk[1], camera->eye.chunk[2] },
        .eye_offset = { camera->eye.offset[0], camera->eye.offset[1], camera->eye.offset[2] },
    };
    camera_view_projection(camera, aspect, placement.view_proj);
    /* The ladders after the rest, so that their cut fragments are shaded only where nothing nearer
       hides them. */
    const struct {
        sg_pipeline pipeline;
        sg_view drawn;
        uint32_t runs;
    } passes[] = {
        { renderer->pipeline, renderer->drawn_view, renderer->cull.drawn_count },
        { renderer->ladder_pipeline, renderer->ladder_drawn_view, renderer->cull.ladder_count },
    };
    for (size_t pass = 0; pass < sizeof passes / sizeof *passes; pass++) {
        if (passes[pass].runs == 0) {
            continue;
        }
        sg_apply_pipeline(passes[pass].pipeline);
        sg_apply_bindings(&(sg_bindings){
            .views = { renderer->quads_view, renderer->headers_view, passes[pass].drawn, carried->grids_view,
                       beams->boxes_view },
        });
        sg_apply_uniforms(0, &SG_RANGE(placement));
        sg_apply_uniforms(1, &SG_RANGE(renderer->light));
        sg_apply_uniforms(2, &(sg_range){ sky, sizeof *sky });
        sg_apply_uniforms(3, &(sg_range){ seen, sizeof *seen });
        sg_apply_uniforms(4, &(sg_range){ beamed, sizeof *beamed });
        sg_draw(0, QUAD_VERTICES, (int)(passes[pass].runs * MORK_RUN_QUADS));
    }
}

void terrain_level_stats(const TerrainRenderer *renderer, const Camera *camera, TerrainLevelStats out[3])
{
    for (int lvl = 0; lvl < 3; lvl++) {
        out[lvl] = (TerrainLevelStats){ .min_ring = UINT32_MAX };
    }
    const TerrainCull *cull = &renderer->cull;
    if (cull->page_count == 0) {
        return;
    }
    uint32_t count_mask = (1u << MORK_PAGE_COUNT_BITS) - 1u;
    const struct {
        const uint32_t *runs;
        uint32_t count;
    } lists[] = {
        { cull->drawn_runs, cull->drawn_count },
        { cull->ladder_runs, cull->ladder_count },
    };
    for (size_t l = 0; l < sizeof lists / sizeof *lists; l++) {
        for (uint32_t i = 0; i < lists[l].count; i++) {
            uint32_t run_id = lists[l].runs[i];
            uint32_t page = run_id / TERRAIN_PAGE_RUNS;
            uint32_t run = run_id % TERRAIN_PAGE_RUNS;
            if (page >= cull->page_count) {
                continue;
            }
            uint8_t lvl = renderer->page_levels != nullptr ? renderer->page_levels[page] : 0;
            if (lvl >= 3) {
                lvl = 0;
            }
            const int32_t *header = &cull->page_headers[(size_t)page * TERRAIN_HEADER_INTS];
            uint32_t page_quads = (uint32_t)header[3] & count_mask;
            uint32_t start = run * MORK_RUN_QUADS;
            uint32_t quads = 0;
            if (page_quads > start) {
                uint32_t rem = page_quads - start;
                quads = rem < MORK_RUN_QUADS ? rem : MORK_RUN_QUADS;
            }
            uint64_t farthest = 0;
            for (int axis = 0; axis < 3; axis++) {
                int64_t diff = (int64_t)header[axis] - camera->eye.chunk[axis];
                uint64_t dist = (uint64_t)(diff < 0 ? -diff : diff);
                if (dist > farthest) {
                    farthest = dist;
                }
            }
            uint32_t ring = farthest > UINT32_MAX ? UINT32_MAX : (uint32_t)farthest;
            out[lvl].runs++;
            out[lvl].quads += quads;
            if (ring < out[lvl].min_ring) {
                out[lvl].min_ring = ring;
            }
            if (ring > out[lvl].max_ring) {
                out[lvl].max_ring = ring;
            }
        }
    }
}
