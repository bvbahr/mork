#include "terrain.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "look.h"
#include "shader_discards.h"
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
constexpr size_t HEADER_BYTES = TERRAIN_HEADER_INTS * sizeof(int32_t);
/* A quad is an instance of a strip of two triangles: the instance names the quad and the vertex its
   corner, so the vertex stage runs once a corner. What terrain costs the GPU is how often that
   stage runs (L-GD2FKL5WRNUN7H5R). */
constexpr int QUAD_VERTICES = 4;

/* The header's constants, spelled into the shaders' source. */
#define GLSL_TEXT(x) #x
#define GLSL_VALUE(x) GLSL_TEXT(x)

/* The stages' sources are one source built twice: for the pages of ladders' faces (MORK_PAGE_LADDERS)
   with LADDERS defined, which draws a panel off its wall and cuts its rails and rungs out with a
   `discard`, and for every other page without, which can never discard. A fragment stage that can
   discard keeps the GPU from writing depth before it shades, for every fragment it draws: drawn in
   one pipeline with the ladders, all terrain cost 11 to 16 % more at p99 on the reference machine
   with no ladder in sight. Each source follows its version line (`versioned`). */
#pragma GCC diagnostic ignored "-Woverlength-strings"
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
    "#ifdef LADDERS\n"
    /* A ladder's face's bit (core/src/world/mesh.rs) that says its rungs lie along z, not x. */
    "const uint RUNGS_ALONG_Z_BIT = 1u << 27u;\n"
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
    /* The corner's sky light, block light and ambient occlusion. */
    "SPAN out vec3 v_light;\n"
    /* Relative to the camera, which with the camera's offset in its chunk is the world voxel's place:
       no varying more (L-Q3SNOLQFDSZW5XB5). */
    "SPAN out vec3 v_seen;\n"
    /* The block, above it the steps coarser than every voxel the quad was meshed at, and above those
       a ladder's RUNGS_ALONG_Z, so that no varying is added. */
    "flat out uint v_block;\n"
    "flat out uint v_face;\n"
    "#ifdef LOOK\n"
    "LOOK_HERE\n"
    "#ifndef FACETS\n"
    "SPAN out vec3 v_normal;\n"
    /* Whether the quad is the riser of a step no higher than its cell. */
    "flat out uint v_riser;\n"
    "#endif\n"
    "#endif\n"
    "#ifdef EVEN_LIGHT\n"
    /* Ground that one light lies on all of needs nothing of its quad as meshed. */
    "void main() {\n"
    "  uint quad = uint(gl_InstanceID);\n"
    "  uint run = drawn[uint(gl_VertexID) / 4u + quad / RUN_QUADS];\n"
    "  bool dark = (run >> 30) != 0u;\n"
    "  run &= 0x3fffffffu;\n"
    "  look_even_vertex(headers[run / PAGE_RUNS].xyz, dark, uint(gl_VertexID) & 3u, run * RUN_QUADS + quad % RUN_QUADS);\n"
    "  gl_Position = view_proj * vec4(v_seen, 1.0);\n"
    "}\n"
    "#else\n"
    "void main() {\n"
    "  uint quad = uint(gl_InstanceID);\n"
    "#ifdef FACETS\n"
    "  uint run = drawn[uint(gl_VertexID) / 4u + quad / RUN_QUADS];\n"
    "  bool as_meshed = (run >> 31) != 0u;\n"
    "  run &= 0x7fffffffu;\n"
    "#else\n"
    "  uint run = drawn[quad / RUN_QUADS];\n"
    "#endif\n"
    "  uint vertex = uint(gl_VertexID) & 3u;\n"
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
    "  uint k = CORNERS[vertex];\n"
    /* The corners go round counter-clockwise seen from the positive side of the axis; a negative
       face is seen from the other side, so its triangles go round the other way. */
    "  if ((face & 1u) == 0u && (k & 1u) == 1u) {\n"
    "    k = 4u - k;\n"
    "  }\n"
    "#ifdef FINISH\n"
    /* A face with a slid corner is one voxel square and of every voxel: its slides stand where size and level do
       (core/src/world/mesh.rs). */
    "  bool slid = (shape >> 31) != 0u;\n"
    "  uint wide = slid ? 0u : shape >> 18 & 15u, high = slid ? 0u : shape >> 22 & 15u;\n"
    "  uint level = slid ? 0u : look >> 24;\n"
    "#else\n"
    "  uint wide = shape >> 18 & 15u, high = shape >> 22 & 15u;\n"
    "  uint level = look >> 24;\n"
    "#endif\n"
    "  uvec3 corner = uvec3(shape & 31u, shape >> 5 & 31u, shape >> 10 & 31u);\n"
    "  corner[(axis + 1u) % 3u] += (k == 1u || k == 2u) ? wide + 1u : 0u;\n"
    "  corner[(axis + 2u) % 3u] += k >= 2u ? high + 1u : 0u;\n"
    "#ifdef UNSEEN_KIND\n"
    /* A window's block draws no faces up close: a cover of its own shows its sash and pane (look.c's dress). */
    "  if ((look & 63u) == UNSEEN_KIND && level == 0u) {\n"
    "    gl_Position = vec4(0.0, 0.0, 0.0, 1.0);\n"
    "    return;\n"
    "  }\n"
    "#endif\n"
    "  uint slant = (shape >> 31) != 0u ? 0u : (shape >> 28 & 7u);\n"
    "  if (slant >= 1u && slant <= 4u) {\n"
    "    bool raise = (slant == 1u && (k == 1u || k == 2u)) || (slant == 2u && (k == 2u || k == 3u))\n"
    "              || (slant == 3u && (k == 0u || k == 3u)) || (slant == 4u && (k == 0u || k == 1u));\n"
    "    corner.y += raise ? wide + 1u : 0u;\n"
    "  } else if (slant == 5u) {\n"
    "    if ((axis == 0u && k == 1u) || (axis == 2u && k == 3u)) { corner.y -= axis == 0u ? wide + 1u : high + 1u; }\n"
    "  } else if (slant == 6u) {\n"
    "    if (k == 2u) { corner.y -= axis == 0u ? wide + 1u : high + 1u; }\n"
    "  }\n"
    "  v_seen = vec3(header.xyz - eye_chunk.xyz) * CHUNK_METRES + vec3(corner) * VOXEL_METRES - eye_offset.xyz;\n"
    "#ifdef LADDERS\n"
    /* A ladder's face that stands is its panel, on its wall's plane, and is drawn off it toward the
       climber; a run's top, the one that lies, shares no other face's plane. */
    "  if (axis != 1u) {\n"
    "    v_seen[axis] += ((face & 1u) == 1u ? PANEL_GAP : -PANEL_GAP) * VOXEL_METRES;\n"
    "  }\n"
    "#endif\n"
    "  uint lit = light >> (8u * k);\n"
    "  v_light = vec3(float(lit >> 4 & 15u), float(lit & 15u), float(look >> (16u + 2u * k) & 3u));\n"
    "#ifdef FINISH\n"
    "  v_block = look & 0x7ffu | level << 16;\n"
    "#else\n"
    "  v_block = look & 0xffffu | level << 16;\n"
    "#endif\n"
    "  if (slant != 0u) {\n"
    "    v_block |= slant << 11u;\n"
    "  }\n"
    "#ifdef LADDERS\n"
    "  v_block |= (shape & RUNGS_ALONG_Z_BIT) >> 3;\n"
    "#endif\n"
    "  v_face = face;\n"
    "#ifdef FACETS\n"
    "  look_facet_vertex(header.xyz, face, vertex, page * PAGE_QUADS + slot, as_meshed);\n"
    "#elif defined(LOOK)\n"
    "  v_normal = vec3(0.0);\n"
    "  v_normal[axis] = (face & 1u) == 1u ? 1.0 : -1.0;\n"
    "  v_riser = 0u;\n"
    "  int edge = 1 << int(level);\n"
    "  ivec3 low = header.xyz * 16 + ivec3(shape & 31u, shape >> 5 & 31u, shape >> 10 & 31u);\n"
    "  bool lit_by_slope = edge > 1 ? look_parts[1].z > 0.0 : look_parts[0].x > 0.0;\n"
    "  if (lit_by_slope && face != 2u) {\n"
    /* The column the face is of: a side that looks up an axis lies on its block's far plane. */
    "    ivec2 own = low.xz;\n"
    "    if (face == 1u) { own.x -= edge; }\n"
    "    if (face == 5u) { own.y -= edge; }\n"
    "    uvec4 corners = look_columns[look_at(own)];\n"
    "    uvec4 rest = look_columns[look_at(own) + 1];\n"
    "    int top = int(uintBitsToFloat(rest.x));\n"
    "    bool natural = (rest.z & 4u) != 0u;\n"
    "    if (face == 3u && top == low.y && natural) {\n"
    "      v_normal = look_normal(look_slope(corners[k]));\n"
    "      v_seen.y += look_rise(corners[k]) * VOXEL_METRES * float(edge);\n"
    "      if (edge == 1 || look_parts[1].z > 1.0) { v_light.z = float(corners[k] >> 24 & 3u); }\n"
    "    } else if (axis != 1u && natural && top == low.y + edge) {\n"
    "      ivec2 front = own;\n"
    "      if (axis == 0u) { front.x += face == 1u ? edge : -edge; } else { front.y += face == 5u ? edge : -edge; }\n"
    "      if (int(uintBitsToFloat(look_columns[look_at(front) + 1].x)) >= top - edge) {\n"
    "        uint near = corners.x;\n"
    "        v_normal = look_normal(look_slope(near));\n"
    "        v_riser = 1u;\n"
    "        v_light.z = 3.0;\n"
    "      }\n"
    "    }\n"
    "  }\n"
    "#endif\n"
    /* Last, on the corner as placed: a slide lies in the face's plane, in steps of a third of 70 mm
       (MAX_SLIDE_MM), two's complement, u then v, two corners to twelve bits. */
    "#ifdef FINISH\n"
    "  if (slid) {\n"
    "    uint pair = k < 2u ? (shape >> 18 & 255u) | (shape >> 27 & 15u) << 8 : (look >> 11 & 31u) | (look >> 24 & 127u) << 5;\n"
    "    int code = int(pair >> (6u * (k & 1u)));\n"
    "    v_seen[(axis + 1u) % 3u] += float(bitfieldExtract(code, 0, 3)) * (0.07 / 3.0);\n"
    "    v_seen[(axis + 2u) % 3u] += float(bitfieldExtract(code, 3, 3)) * (0.07 / 3.0);\n"
    "  }\n"
    "#endif\n"
    "  gl_Position = view_proj * vec4(v_seen, 1.0);\n"
    "}\n"
    "#endif\n";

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
    "SPAN in vec3 v_light;\n"
    "SPAN in vec3 v_seen;\n"
    "flat in uint v_block;\n"
    "flat in uint v_face;\n"
    "const uint KINDS = " GLSL_VALUE(MORK_BLOCK_KINDS) "u;\n"
    /* An open corner's occlusion: the most its two bits hold. */
    "const float OPEN = 3.0;\n"
    "const float VOXEL_METRES = float(" GLSL_VALUE(MORK_CHUNK_EDGE_METRES) ") / float(" GLSL_VALUE(
        MORK_CHUNK_EDGE_VOXELS) ");\n"
    "#ifdef LADDERS\n"
    /* A ladder's bit of `v_block`. */
    "const uint RUNGS_ALONG_Z = 1u << 24u;\n"
    /* Whether the point `p`, in voxels, of a ladder's face `face` whose `v_block` is `block` is cut
       away: a ladder's face is drawn only where its rails and rungs are. The rails run along the climb
       near each voxel's two sides across the ladder, and two rungs a voxel cross between them. A run's
       top climbs toward its wall, as the climber goes over it. */
    "bool cut(vec3 p, uint block, uint face) {\n"
    "  uint across = (block & RUNGS_ALONG_Z) != 0u ? 2u : 0u;\n"
    "  uint climb = 3u - (face >> 1) - across;\n"
    "  float from_middle = abs(fract(p[across]) - 0.5);\n"
    "  bool rail = from_middle > 0.32 && from_middle < 0.44;\n"
    "  bool rung = from_middle < 0.44 && abs(fract(p[climb] * 2.0) - 0.5) < 0.1;\n"
    "  return !rail && !rung;\n"
    "}\n"
    "#endif\n"
    /* The steps coarser than every voxel a quad of `v_block` `block` was meshed at, below a ladder's
       bit. */
    "int coarse_of(uint block) {\n"
    "#ifdef LADDERS\n"
    "  return int(block >> 16 & 255u);\n"
    "#else\n"
    "  return int(block >> 16);\n"
    "#endif\n"
    "}\n"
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
    "layout(location = 0) out vec4 frag;\n"
    "#ifdef FINISH\n"
    "uniform vec4 dirts[KINDS];\n"
    /* The face's panel's share of the finish, on the block's colour before any light: what a soiled panel goes toward,
       by its step, then its tone. A face with no tone states no finish. */
    "vec3 finished(vec3 colour, uint block) {\n"
    "  uint tone = block >> 6 & 7u, dirt = block >> 9 & 3u;\n"
    "  if (tone == 0u) {\n"
    "    return colour;\n"
    "  }\n"
    "  vec4 soil = dirts[block & 63u];\n"
    "  if (dirt != 0u) {\n"
    "    colour = mix(colour, soil.rgb, 0.375 + 0.175 * float(dirt));\n"
    "  }\n"
    "  return colour * (1.0 + soil.a * (float(tone) - 4.0) / 3.0);\n"
    "}\n"
    "#else\n"
    "#define finished(colour, block) (colour)\n"
    "#endif\n"
    "#ifdef LOOK\n"
    "LOOK_HERE\n"
    "#ifndef FACETS\n"
    "SPAN in vec3 v_normal;\n"
    "flat in uint v_riser;\n"
    "#endif\n"
    "#endif\n"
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
    "  int coarse = coarse_of(v_block);\n"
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
    "#ifdef LADDERS\n"
    "  if (cut(v_seen / VOXEL_METRES + carried_eye.xyz, v_block, v_face)) {\n"
    "    discard;\n"
    "  }\n"
    "#endif\n"
    "#ifdef BARE_PIXELS\n"
    "  frag = vec4(v_light / 15.0, 1.0);\n"
    "  return;\n"
    "#endif\n"
    "#ifdef EVEN_LIGHT\n"
    "  frag = vec4(look_unpacked(v_ground.w) * v_air.a + v_air.rgb, 1.0);\n"
    "  return;\n"
    "#endif\n"
    "  int coarse = coarse_of(v_block);\n"
    "  float sky_level = sky_lit(v_light.x);\n"
    "  vec3 tint = vec3(0.0);\n"
    "  float most = 0.0;\n"
    "  float carried = carried_count.x > 0 ? carried_light(tint, most) : 0.0;\n"
    "  if (beam_count.x > 0) {\n"
    "    carried = max(carried, beam_light(v_seen / VOXEL_METRES + carried_eye.xyz, normal_of(v_face), coarse > 0, curve, tint, most));\n"
    "  }\n"
    "  float level = max(max(sky_level, v_light.y), carried);\n"
    "  float bright = brightness(curve, level);\n"
    "  float open = mix(curve.y, 1.0, v_light.z / OPEN);\n"
    "  float face = faces[v_face >> 2][v_face & 3u];\n"
    "  vec3 albedo = finished(colours[v_block & 63u].rgb, v_block);\n"
    "#ifdef FACETS\n"
    "  const vec3 fire = vec3(1.0);\n"
    "#ifdef NATURAL\n"
    "  frag = vec4(look_ground_drawn(curve, fog, v_seen, v_light, carried), 1.0);\n"
    "#else\n"
    "  vec4 kind = colours[v_block & 63u];\n"
    "  frag = vec4(look_terrain(curve, fog, v_seen, finished(kind.rgb, v_block), kind.a, v_face | (v_block >> 11 & 7u) << 3, v_light, carried), 1.0);\n"
    "#endif\n"
    "  return;\n"
    "#else\n"
    "#ifdef LOOK\n"
    "  vec3 place = v_seen / VOXEL_METRES + look_eye.xyz;\n"
    "  vec3 n = normalize(v_normal);\n"
    "  uint axis = v_face >> 1;\n"
    "  albedo = look_albedo(albedo, colours[v_block & 63u].a, place, axis, n, axis != 1u && v_riser == 0u);\n"
    /* A slanted block's incline takes half of its top's share and half of its side's, as an incline of the ground does. */
    "  uint slant = v_block >> 11 & 7u;\n"
    "  if (slant >= 1u && slant <= 4u) { face = 0.5 * face + 0.5 * (slant == 1u ? faces[1].x : slant == 2u ? faces[0].x : slant == 3u ? faces[1].y : faces[0].y); }\n"
    "  float sunlit = look_sunlit(v_seen, v_riser == 1u ? vec3(0.0, 1.0, 0.0) : n);\n"
    /* Only where the sky lights the place, and as much as it does. */
    "  float open_sky = smoothstep(9.0, 15.0, v_light.x) * clamp(sky_level / max(level, 0.001), 0.0, 1.0);\n"
    "  albedo *= look_shade(n, v_riser == 1u && look_parts[0].y == 0.0 ? 1.0 : face, sunlit, open_sky);\n"
    "  face = 1.0;\n"
    "  vec3 fire = look_parts[1].w > 0.0 ? vec3(1.0, 0.74, 0.42) : vec3(1.0);\n"
    "#else\n"
    "  const vec3 fire = vec3(1.0);\n"
    "#endif\n"
    "#endif\n"
    "  vec3 lit = lit_surface(albedo, bright, open, face);\n"
    "  if (carried > 0.0) {\n"
    "    carried_tint(tint, most, curve, sky_level, sky_light.rgb);\n"
    "    carried_tint(tint, most, curve, v_light.y, fire);\n"
    "    lit = lit_hue(lit, tint / most);\n"
    "  } else if (v_light.y < sky_level) {\n"
    "    vec3 hue = sky_light.rgb;\n"
    "    if (v_light.y > 0.0) {\n"
    "      hue = max(hue, fire * pow(brightness(curve, v_light.y) / bright, 1.0 / GAMMA));\n"
    "    }\n"
    "    lit = lit_hue(lit, hue);\n"
    "  }\n"
    "#ifdef LOOK\n"
    "#ifndef FACETS\n"
    "  else if (v_light.y > 0.0) {\n"
    "    lit = lit_hue(lit, max(fire, sky_light.rgb * pow(brightness(curve, sky_level) / bright, 1.0 / GAMMA)));\n"
    "  }\n"
    "  frag = vec4(look_fade(curve, fog, lit, level, v_light.x, v_seen), 1.0);\n"
    "  return;\n"
    "#endif\n"
    "#endif\n"
    "  frag = vec4(fade(curve, fog, lit_checked(lit, v_seen, coarse > 0 ? CHECK_COARSE : CHECK_FINE), level, v_light.x, length(v_seen)), 1.0);\n"
    "}\n";

/* The vertex stage's uniforms: the camera, its chunk apart from its offset in it. */
typedef struct TerrainPlacement {
    float view_proj[16];
    int32_t eye_chunk[4];
    float eye_offset[4];
} TerrainPlacement;

/* Room for a stage's source, joined at init (`versioned`, `carried_shader`). */
constexpr size_t TERRAIN_SOURCE_CAPACITY = 131072;

/* Which pages, or under the look study's `facets` which runs, a pipeline draws. */
typedef enum TerrainPages { OTHER_PAGES, LADDER_PAGES, NATURAL_PAGES, EVEN_PAGES } TerrainPages;

/* `source` after the version line, which says what SPAN is, and, for the ladders' pipeline, LADDERS' definition, written into
   `out`, `capacity` bytes long. Null, after saying why on stderr, when it does not fit. */
static const char *versioned(char *out, size_t capacity, const char *source, TerrainPages pages)
{
    /* The look study's plain side, as the mesher takes it (core/src/world/mesh.rs): its stages are built without the
       finish's lines, so that it pays for none of them. */
    const char *finish = getenv("MORK_LOOK_PLAIN") != nullptr ? "" : "#define FINISH\n";
    char unseen[40] = "";
    if (look_unseen_kind() != 0) {
        snprintf(unseen, sizeof unseen, "#define UNSEEN_KIND %du\n", look_unseen_kind());
    }
    int written = snprintf(out, capacity, "%s%s%s%s%s%s%s%s%s", look_glsl_version(), finish, unseen, look_on() ? "#define LOOK\n" : "",
                           look_has(LOOK_FACETS) ? "#define FACETS\n" : "",
                           look_has(LOOK_BARE_PIXELS) ? "#define BARE_PIXELS\n" : "",
                           pages == LADDER_PAGES ? "#define LADDERS\n" : "",
                           pages == NATURAL_PAGES ? "#define NATURAL\n"
                           : pages == EVEN_PAGES  ? "#define NATURAL\n#define EVEN_LIGHT\n" : "", source);
    if (written < 0 || (size_t)written >= capacity) {
        fprintf(stderr, "terrain: a shader's source is past its %zu bytes\n", capacity);
        return nullptr;
    }
    return out;
}

/* `source` with the study's shared GLSL where it says LOOK_HERE, into `out`. */
static const char *with_look(char *out, size_t capacity, const char *source, const char *shared)
{
    const char *here = source == nullptr ? nullptr : strstr(source, "LOOK_HERE\n");
    if (here == nullptr) {
        return source;
    }
    int written = snprintf(out, capacity, "%.*s%s%s", (int)(here - source), source, look_on() ? shared : "",
                           here + strlen("LOOK_HERE\n"));
    return written < 0 || (size_t)written >= capacity ? nullptr : out;
}

/* The pipeline of `pages`, and in `discards` whether its fragment stage, as assembled, can discard. */
static sg_pipeline make_pipeline(LightCheckShading check, TerrainPages pages, ShaderDiscards *discards)
{
    *discards = SHADER_DISCARDS_UNKNOWN;
    static char vertex[TERRAIN_SOURCE_CAPACITY];
    static char version[TERRAIN_SOURCE_CAPACITY];
    static char head[TERRAIN_SOURCE_CAPACITY];
    static char fragment[TERRAIN_SOURCE_CAPACITY];
    static char after[TERRAIN_SOURCE_CAPACITY];
    const char *vertex_source = versioned(vertex, sizeof vertex, TERRAIN_VS, pages);
    const char *head_source = versioned(version, sizeof version, TERRAIN_FS_HEAD, pages);
    const char *checked = head_source == nullptr ? nullptr : light_check_head(head, sizeof head, head_source, check);
    const char *beamed = beams_shader(after, sizeof after, TERRAIN_FS);
    const char *source =
        checked == nullptr || beamed == nullptr ? nullptr : carried_shader(fragment, sizeof fragment, checked, beamed);
    static char vertex_look[TERRAIN_SOURCE_CAPACITY], fragment_look[TERRAIN_SOURCE_CAPACITY];
    vertex_source = with_look(vertex_look, sizeof vertex_look, vertex_source, look_terrain_vs());
    source = with_look(fragment_look, sizeof fragment_look, source, look_terrain_fs());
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
                [4] = { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = MORK_BLOCK_KINDS, .glsl_name = "dirts" },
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
        .label = pages == LADDER_PAGES ? "terrain ladders shader" : "terrain shader",
    };
    if (look_on()) {
        description.uniform_blocks[5] = (sg_shader_uniform_block){
            .stage = SG_SHADERSTAGE_VERTEX, .size = sizeof(LookUniforms), .glsl_uniforms = { LOOK_UNIFORMS },
        };
        description.uniform_blocks[6] = (sg_shader_uniform_block){
            .stage = SG_SHADERSTAGE_FRAGMENT, .size = sizeof(LookUniforms), .glsl_uniforms = { LOOK_UNIFORMS },
        };
        description.views[5].storage_buffer = (sg_shader_storage_buffer_view){
            .stage = SG_SHADERSTAGE_VERTEX, .readonly = true, .glsl_binding_n = LOOK_GROUND_VS,
        };
        description.views[6].storage_buffer = (sg_shader_storage_buffer_view){
            .stage = SG_SHADERSTAGE_FRAGMENT, .readonly = true, .glsl_binding_n = LOOK_GROUND_FS,
        };
        if (look_has(LOOK_FACETS)) {
            description.views[8].storage_buffer = (sg_shader_storage_buffer_view){
                .stage = SG_SHADERSTAGE_VERTEX, .readonly = true, .glsl_binding_n = LOOK_MOVED_VS,
            };
        }
        description.views[7].texture = (sg_shader_texture_view){
            .stage = SG_SHADERSTAGE_FRAGMENT, .image_type = SG_IMAGETYPE_ARRAY,
            .sample_type = SG_IMAGESAMPLETYPE_FLOAT,
        };
        description.samplers[0] = (sg_shader_sampler){
            .stage = SG_SHADERSTAGE_FRAGMENT, .sampler_type = SG_SAMPLERTYPE_FILTERING,
        };
        description.texture_sampler_pairs[0] = (sg_shader_texture_sampler_pair){
            .stage = SG_SHADERSTAGE_FRAGMENT, .view_slot = 7, .sampler_slot = 0, .glsl_name = "look_surface",
        };
    }
    sg_shader shader = sg_make_shader(&description);
    /* Strictly nearer: drawn after the actors, the terrain leaves them in front where the two lie at
       one depth, and its own faces never overlap at one. */
    return sg_make_pipeline(&(sg_pipeline_desc){
        .shader = shader,
        .color_count = check.on ? 2 : 1,
        .colors = { [0].pixel_format = WORLD_COLOUR_FORMAT, [1].pixel_format = LIGHT_CHECK_FORMAT },
        .depth = { .pixel_format = WORLD_DEPTH_FORMAT, .compare = SG_COMPAREFUNC_LESS, .write_enabled = true },
        .sample_count = look_samples(),
        .primitive_type = SG_PRIMITIVETYPE_TRIANGLE_STRIP,
        /* The look study's facets fold here and there, on crests above all, and the backs of the faces fill
           the slits that opens. */
        .cull_mode = look_has(LOOK_FACETS) && !look_has(LOOK_ONE_SIDED) ? SG_CULLMODE_NONE : SG_CULLMODE_BACK,
        .face_winding = SG_FACEWINDING_CCW,
        .label = pages == LADDER_PAGES ? "terrain ladders pipeline" : "terrain pipeline",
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
        .fog = fog_of(view),
        .curve = light_curve(view, view->light_occluded),
    };
    memcpy(light.faces, view->light_faces, sizeof view->light_faces);
    /* In linear terms, once, as the fragment stage lights them. */
    for (size_t kind = 0; kind < MORK_BLOCK_KINDS; kind++) {
        for (size_t channel = 0; channel < 3; channel++) {
            light.colours[kind][channel] = linear(content->block_colours[kind][channel]);
        }
        light.colours[kind][3] = look_on() ? look_layer(content, kind) : content->block_colours[kind][3];
        const MorkFinish *finish = &content->blocks.finish[kind];
        for (size_t channel = 0; channel < 3; channel++) {
            light.dirts[kind][channel] = linear((float)finish->dirt_colour[channel] / 255.0f);
        }
        light.dirts[kind][3] = (float)finish->tone_percent / 100.0f;
    }
    look_take_kinds(content);
    return light;
}

void terrain_recolour(TerrainRenderer *renderer, const MorkViewSettings *view, const MorkContent *content)
{
    renderer->light = light_of(view, content);
}

/* The near runs' own pipelines: the shaders are those of the farther ones'. */
static bool make_near(TerrainRenderer *renderer)
{
    const sg_pipeline from[2] = { renderer->natural_pipeline, renderer->even_pipeline };
    sg_pipeline *const to[2] = { &renderer->natural_near_pipeline, &renderer->even_near_pipeline };
    bool made = true;
    for (int i = 0; i < 2; i++) {
        if (to[i]->id != SG_INVALID_ID) {
            sg_destroy_pipeline(*to[i]);
        }
        sg_pipeline_desc description = sg_query_pipeline_desc(from[i]);
        description.cull_mode = SG_CULLMODE_BACK;
        *to[i] = sg_make_pipeline(&description);
        made = made && sg_query_pipeline_state(*to[i]) == SG_RESOURCESTATE_VALID;
    }
    return made;
}

bool terrain_remake(TerrainRenderer *renderer)
{
    sg_pipeline *const pipelines[4] = { [OTHER_PAGES] = &renderer->pipeline, [LADDER_PAGES] = &renderer->ladder_pipeline,
                                        [NATURAL_PAGES] = &renderer->natural_pipeline,
                                        [EVEN_PAGES] = &renderer->even_pipeline };
    bool made = true;
    for (int pages = 0; pages < (look_has(LOOK_FACETS) ? 4 : 2); pages++) {
        if (pipelines[pages]->id != SG_INVALID_ID) {
            sg_destroy_shader(sg_query_pipeline_desc(*pipelines[pages]).shader);
            sg_destroy_pipeline(*pipelines[pages]);
        }
        ShaderDiscards discards;
        *pipelines[pages] = make_pipeline((LightCheckShading){ .darken = 1 }, (TerrainPages)pages, &discards);
        made = made && sg_query_pipeline_state(*pipelines[pages]) == SG_RESOURCESTATE_VALID;
    }
    return made && (!look_has(LOOK_FACETS) || make_near(renderer));
}

bool terrain_supported(void)
{
    return sg_query_backend() == SG_BACKEND_GLCORE && sg_query_features().compute;
}

bool terrain_init(TerrainRenderer *renderer, const MorkSessionSpec *session, const MorkViewSettings *view,
                  const MorkContent *content, LightCheckShading check)
{
    memset(renderer, 0, sizeof *renderer);
    uint32_t page_count = session->mesh_pages;
    renderer->light = light_of(view, content);
    size_t quad_bytes = (size_t)page_count * PAGE_BYTES;
    uint64_t limit = storage_block_limit();
    if (quad_bytes > limit) {
        fprintf(stderr, "terrain: the GPU reads storage buffers of at most %llu bytes, short of the %zu of %u pages\n",
                (unsigned long long)limit, quad_bytes, (unsigned)page_count);
        return false;
    }
    size_t list_bytes = (size_t)page_count * sizeof(uint32_t);
    size_t drawn_bytes = list_bytes * TERRAIN_PAGE_RUNS;
    renderer->changed = malloc(list_bytes);
    if (renderer->changed == nullptr) {
        fprintf(stderr, "terrain: no memory for the list of changed pages\n");
        return false;
    }
    if (!terrain_cull_init(&renderer->cull, page_count, session->resident_chunks)) {
        return false;
    }
    renderer->cull.facets = look_runs();
    size_t header_bytes = (size_t)page_count * HEADER_BYTES;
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
    ShaderDiscards discards, ladders_discard;
    renderer->pipeline = make_pipeline(check, OTHER_PAGES, &discards);
    renderer->ladder_pipeline = make_pipeline(check, LADDER_PAGES, &ladders_discard);
    if (look_runs() != nullptr) {
        ShaderDiscards natural_discards, even_discards;
        renderer->natural_drawn = make_storage(drawn_bytes, "terrain drawn natural runs");
        renderer->natural_drawn_staging = make_staging(drawn_bytes, "terrain drawn natural runs staging");
        renderer->natural_drawn_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = renderer->natural_drawn });
        renderer->natural_pipeline = make_pipeline(check, NATURAL_PAGES, &natural_discards);
        renderer->even_drawn = make_storage(drawn_bytes, "terrain drawn even runs");
        renderer->even_drawn_staging = make_staging(drawn_bytes, "terrain drawn even runs staging");
        renderer->even_drawn_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = renderer->even_drawn });
        renderer->even_pipeline = make_pipeline(check, EVEN_PAGES, &even_discards);
        if (sg_query_pipeline_state(renderer->natural_pipeline) != SG_RESOURCESTATE_VALID
            || natural_discards != SHADER_DISCARDS_NEVER || sg_query_pipeline_state(renderer->even_pipeline) != SG_RESOURCESTATE_VALID
            || even_discards != SHADER_DISCARDS_NEVER || !make_near(renderer)) {
            fprintf(stderr, "terrain: the GPU refused the natural ground's pipeline, or it may discard\n");
            return false;
        }
    }
    const sg_buffer buffers[] = {
        renderer->quads,         renderer->headers,         renderer->drawn,         renderer->ladder_drawn,
        renderer->quads_staging, renderer->headers_staging, renderer->drawn_staging, renderer->ladder_drawn_staging,
    };
    for (size_t i = 0; i < sizeof buffers / sizeof *buffers; i++) {
        if (sg_query_buffer_state(buffers[i]) != SG_RESOURCESTATE_VALID) {
            fprintf(stderr, "terrain: the GPU refused a buffer for %u pages\n", (unsigned)page_count);
            return false;
        }
    }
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

bool terrain_upload(TerrainRenderer *renderer, MorkCore *core, const Camera *camera)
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
    look_ground(&terrain, camera);
    uint32_t count = terrain.dirty_count;
    if (count > 0) {
        memcpy(renderer->changed, terrain.dirty, (size_t)count * sizeof *renderer->changed);
        qsort(renderer->changed, count, sizeof *renderer->changed, compare_pages);
    }
    /* The look study's faceted ground, once built, has every page's quads in an order of its own. */
    const uint32_t *drawn = look_pages();
    if (drawn != nullptr) {
        write_staging(renderer->quads_staging, drawn, 0, renderer->cull.page_count * PAGE_BYTES);
        copy_staged(renderer->quads_staging, renderer->quads, 0, renderer->cull.page_count * PAGE_BYTES);
    }
    /* Every write to a staging buffer comes before its first copy in the frame. */
    for (uint32_t first = 0, end = 0; first < count; first = end) {
        end = run_end(renderer->changed, count, first);
        uint32_t page = renderer->changed[first], pages = end - first;
        if (drawn == nullptr) {
            write_staging(renderer->quads_staging, terrain.pages, page * PAGE_BYTES, pages * PAGE_BYTES);
        }
        write_staging(renderer->headers_staging, terrain.page_headers, page * HEADER_BYTES, pages * HEADER_BYTES);
    }
    for (uint32_t first = 0, end = 0; first < count; first = end) {
        end = run_end(renderer->changed, count, first);
        uint32_t page = renderer->changed[first], pages = end - first;
        if (drawn == nullptr) {
            copy_staged(renderer->quads_staging, renderer->quads, page * PAGE_BYTES, pages * PAGE_BYTES);
        }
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
    terrain_cull_list(&renderer->cull, camera, aspect);
    renderer->culled_for = *camera;
    renderer->culled_aspect = aspect;
    /* Every write to a staging buffer comes before its first copy in the frame; each list has its own. */
    upload_runs(renderer->drawn_staging, renderer->drawn, renderer->cull.drawn_runs, renderer->cull.drawn_count);
    upload_runs(renderer->ladder_drawn_staging, renderer->ladder_drawn, renderer->cull.ladder_runs,
                renderer->cull.ladder_count);
    upload_runs(renderer->natural_drawn_staging, renderer->natural_drawn, renderer->cull.natural_runs,
                renderer->cull.natural_count);
    upload_runs(renderer->even_drawn_staging, renderer->even_drawn, renderer->cull.even_runs, renderer->cull.even_count);
}

bool terrain_culled_for(const TerrainRenderer *renderer, const Camera *camera, float aspect)
{
    return camera_same(&renderer->culled_for, camera) && renderer->culled_aspect == aspect;
}

void terrain_stirred(TerrainRenderer *renderer, const CarriedUniforms *seen, const BeamUniforms *beamed)
{
    if (renderer->cull.facets == nullptr) {
        return;
    }
    TerrainStirs *stirs = &renderer->cull.stirs;
    constexpr float VOXEL_METRES = (float)MORK_CHUNK_EDGE_METRES / MORK_CHUNK_EDGE_VOXELS;
    /* A carried light's reads take in a few voxels more than its farthest lit one. */
    constexpr float MARGIN = 6;
    const LookUniforms *look = look_uniforms();
    static_assert(TERRAIN_BODIES >= LOOK_BODIES);
    for (stirs->body_count = 0; stirs->body_count < LOOK_BODIES && look->bodies[stirs->body_count][3] > 0; stirs->body_count++) {
        memcpy(stirs->bodies[stirs->body_count], look->bodies[stirs->body_count], sizeof *stirs->bodies);
    }
    for (int axis = 0; axis < 3; axis++) {
        stirs->away[axis] = -look->sun[axis];
    }
    /* A beam may reach across the whole view, and in a cave the study's torch lights all. */
    stirs->everywhere = look->more[3] > 0 || beamed->count[0] > 0;
    stirs->light_count = (uint32_t)seen->count[0];
    for (uint32_t i = 0; i < stirs->light_count; i++) {
        for (int axis = 0; axis < 3; axis++) {
            stirs->lights[i][axis] = (seen->reach[i][axis] - seen->eye[axis]) * VOXEL_METRES;
        }
        stirs->lights[i][3] = (seen->reach[i][3] + MARGIN) * VOXEL_METRES;
    }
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
    const TerrainCull *cull = &renderer->cull;
    bool skips_rest = look_has(LOOK_SKIP_REST);
    /* The ladders after the rest, so that their cut fragments are shaded only where nothing nearer
       hides them. */
    const struct {
        sg_pipeline pipeline;
        sg_view drawn;
        /* The first run of the list to draw, and the one past the last. */
        uint32_t from, to;
    } passes[] = {
        { renderer->even_near_pipeline, renderer->even_drawn_view, 0, cull->even_near },
        { renderer->natural_near_pipeline, renderer->natural_drawn_view, 0, skips_rest ? 0 : cull->natural_near },
        { renderer->even_pipeline, renderer->even_drawn_view, cull->even_near,
          cull->even_count - (look_has(LOOK_SKIP_DARK) ? cull->dark_count : 0) },
        { renderer->natural_pipeline, renderer->natural_drawn_view, cull->natural_near,
          skips_rest ? cull->natural_near : cull->natural_count },
        { renderer->pipeline, renderer->drawn_view, 0, skips_rest ? 0 : cull->drawn_count },
        { renderer->ladder_pipeline, renderer->ladder_drawn_view, 0, cull->ladder_count },
    };
    for (size_t pass = 0; pass < sizeof passes / sizeof *passes; pass++) {
        if (passes[pass].to <= passes[pass].from) {
            continue;
        }
        sg_apply_pipeline(passes[pass].pipeline);
        sg_bindings bindings = {
            .views = { renderer->quads_view, renderer->headers_view, passes[pass].drawn, carried->grids_view,
                       beams->boxes_view },
        };
        if (look_on()) {
            bindings.views[5] = bindings.views[6] = look_ground_view();
            bindings.views[7] = look_surface_view();
            if (look_has(LOOK_FACETS)) {
                bindings.views[8] = look_moved_view();
            }
            bindings.samplers[0] = look_surface_sampler();
        }
        sg_apply_bindings(&bindings);
        if (look_on()) {
            sg_apply_uniforms(5, &(sg_range){ look_uniforms(), sizeof(LookUniforms) });
            sg_apply_uniforms(6, &(sg_range){ look_uniforms(), sizeof(LookUniforms) });
        }
        sg_apply_uniforms(0, &SG_RANGE(placement));
        sg_apply_uniforms(1, &SG_RANGE(renderer->light));
        sg_apply_uniforms(2, &(sg_range){ sky, sizeof *sky });
        sg_apply_uniforms(3, &(sg_range){ seen, sizeof *seen });
        sg_apply_uniforms(4, &(sg_range){ beamed, sizeof *beamed });
        /* The instances are numbered from 0 in every draw, so the vertices tell where the list begins. */
        sg_draw((int)(passes[pass].from * QUAD_VERTICES), QUAD_VERTICES,
                (int)((passes[pass].to - passes[pass].from) * MORK_RUN_QUADS));
    }
}
