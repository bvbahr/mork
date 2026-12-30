#ifndef MORK_CLIENT_BEAMS_H
#define MORK_CLIENT_BEAMS_H

#include <stdint.h>

#include "camera.h"
#include "mork_core.h"
#include "sokol_gfx.h"

/* The beams (D-ZS43UVPNS5JBWJAV): the GPU mirrors each light slot's beam box one to one in a
   storage buffer, copying through a staging buffer only the boxes of the slots the core names among
   the light slots' changes, and keeps every beam's pose as the core last gave it. Each frame the
   client lists the beams whose box meets the view, and the terrain's fragment stage walks each from
   its eye to the fragment through its box, as the sim's cone light does (`core::world::cone`). The
   mirror is sized for every slot at init (D-PSG42SGCEEZ762OS). GL only, as the terrain is. */

/* The GPU buffers the mirror holds: the storage buffer and its staging buffer. */
constexpr int BEAMS_GPU_BUFFERS = 2;

/* The storage buffer's binding in the terrain's and actors' fragment stage, past the carried lights'. */
#define BEAMS_BINDING 4
/* The actors' packed per-bone flashlight shade records binding in the actors' fragment stage. */
#define SHADES_BINDING 5

/* The frame's beams as the fragment stage takes them: one uniform block, laid out as BEAMS_GLSL_DECLS
   declares it. Each beam is counted in the frame of its eye's chunk, as the sim's is, so that the
   walk's crossing times are the sim's; a fragment is moved into that frame by `frame`. */
typedef struct BeamUniforms {
    /* How many beams are listed. */
    int32_t count[4];
    /* Each listed beam's eye, in voxels from its frame's lowest corner, and its level. */
    float eye[MORK_LIGHT_SLOTS][4];
    /* Its look, of unit length, and the cosine of its half angle. */
    float look[MORK_LIGHT_SLOTS][4];
    /* Its frame's lowest corner, in voxels from the camera's chunk's lowest corner, and its slot. */
    int32_t frame[MORK_LIGHT_SLOTS][4];
    /* Its box's lowest corner, in voxels from its frame's lowest corner. */
    int32_t origin[MORK_LIGHT_SLOTS][4];
    /* Its colour, sRGB, of full value, and its range in voxels. */
    float colour[MORK_LIGHT_SLOTS][4];
} BeamUniforms;

#define BEAMS_TEXT(x) #x
#define BEAMS_VALUE(x) BEAMS_TEXT(x)

/* The uniform block's members, for a shader's description. */
#define BEAM_UNIFORMS                                                                                                  \
    [0] = { .type = SG_UNIFORMTYPE_INT4, .glsl_name = "beam_count" },                                                  \
    [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = MORK_LIGHT_SLOTS, .glsl_name = "beam_eye" },                \
    [2] = { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = MORK_LIGHT_SLOTS, .glsl_name = "beam_look" },               \
    [3] = { .type = SG_UNIFORMTYPE_INT4, .array_count = MORK_LIGHT_SLOTS, .glsl_name = "beam_frame" },                \
    [4] = { .type = SG_UNIFORMTYPE_INT4, .array_count = MORK_LIGHT_SLOTS, .glsl_name = "beam_origin" },               \
    [5] = { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = MORK_LIGHT_SLOTS, .glsl_name = "beam_colour" }

/* For the actor fragment stage, whose bones' flashlight visibility is computed per bone
   (mork_core_actor_shades): each drawn row has two header words (`shaded_mask`, and
   `first_word | (words_per_record << 24)`) followed by compacted per-beam bone bit-records in
   ascending slot order. A slot with its bit set in `beam_shaded` reads the bone's bit from the
   packed record; one without it falls back to the exact voxel walk `beam_clear`. Joined between
   BEAMS_GLSL_CLEAR and BEAMS_GLSL_LIGHT, whose calls of the walk it takes over, so that a stage
   without it has the walk's source unchanged. */
#define BEAMS_GLSL_SHADE                                                                                               \
    "layout(std430, binding = " BEAMS_VALUE(SHADES_BINDING) ") readonly buffer ActorShades { uint actor_shades[]; };\n" \
    "uint beam_shaded = 0u;\n"                                                                                         \
    "uint beam_shade_first = 0u;\n"                                                                                    \
    "uint beam_shade_wpr = 0u;\n"                                                                                      \
    "uint beam_shade_bone = 0u;\n"                                                                                     \
    "void beam_shade_begin(uint row, uint bone) {\n"                                                                   \
    "  uint i = row * 2u;\n"                                                                                           \
    "  beam_shaded = actor_shades[i];\n"                                                                               \
    "  uint meta = actor_shades[i + 1u];\n"                                                                            \
    "  beam_shade_first = meta & 0x00ffffffu;\n"                                                                       \
    "  beam_shade_wpr = meta >> 24u;\n"                                                                                \
    "  beam_shade_bone = bone;\n"                                                                                      \
    "}\n"                                                                                                              \
    "bool beam_clear_or_shaded(int i, vec3 point) {\n"                                                                 \
    "  uint slot = uint(beam_frame[i].w);\n"                                                                           \
    "  if (((beam_shaded >> slot) & 1u) != 0u) {\n"                                                                    \
    "    uint rank = uint(bitCount(beam_shaded & ((1u << slot) - 1u)));\n"                                             \
    "    uint at = beam_shade_first + rank * beam_shade_wpr + (beam_shade_bone >> 5u);\n"                              \
    "    return ((actor_shades[at] >> (beam_shade_bone & 31u)) & 1u) != 0u;\n"                                         \
    "  }\n"                                                                                                            \
    "  return beam_clear(i, point);\n"                                                                                 \
    "}\n"                                                                                                              \
    "#define beam_clear beam_clear_or_shaded\n"

/* The boxes' storage and the frame's beams, and how a fragment walks them; after CARRIED_GLSL, whose
   `carried_tint` and `carried_shows` it uses. Split into parts joined at init (`beams_shader`), as C bounds the
   length of one string literal. */
#define BEAMS_GLSL_DECLS                                                                                               \
    "const int BEAM_SIDE = " BEAMS_VALUE(MORK_BEAM_BOX_SIDE) ";\n"                                                     \
    "const int BEAM_REACH = " BEAMS_VALUE(MORK_BEAM_REACH) ";\n"                                                       \
    "const uint BEAM_BLOCKS = " BEAMS_VALUE(MORK_BEAM_BLOCKS_A_SIDE) "u;\n"                                            \
    "const uint BEAM_WORDS = " BEAMS_VALUE(MORK_BEAM_BOX_WORDS) "u;\n"                                                 \
    "const uint BEAM_SHAPES_AT = " BEAMS_VALUE(MORK_BEAM_SHAPES_AT) "u;\n"                                             \
    "const uint BEAM_SLANTS_AT = " BEAMS_VALUE(MORK_BEAM_SLANTS_AT) "u;\n"                                             \
    "const uint BEAM_SHAPE_WORDS = " BEAMS_VALUE(MORK_BEAM_SHAPE_WORDS) "u;\n"                                         \
    "const uint BEAM_AHEAD_AT = " BEAMS_VALUE(MORK_BEAM_AHEAD_AT) "u;\n"                                               \
    "const uint BEAM_TILES = " BEAMS_VALUE(MORK_BEAM_AHEAD_TILES) "u;\n"                                               \
    "const float BEAM_A_VOXEL = " BEAMS_VALUE(MORK_BEAM_AHEAD_A_VOXEL) ".0;\n"                                         \
    "layout(std430, binding = " BEAMS_VALUE(BEAMS_BINDING) ") readonly buffer Beams { uint beams[]; };\n"              \
    "uniform ivec4 beam_count;\n"                                                                                      \
    "uniform vec4 beam_eye[" BEAMS_VALUE(MORK_LIGHT_SLOTS) "];\n"                                                      \
    "uniform vec4 beam_look[" BEAMS_VALUE(MORK_LIGHT_SLOTS) "];\n"                                                     \
    "uniform ivec4 beam_frame[" BEAMS_VALUE(MORK_LIGHT_SLOTS) "];\n"                                                   \
    "uniform ivec4 beam_origin[" BEAMS_VALUE(MORK_LIGHT_SLOTS) "];\n"                                                  \
    "uniform vec4 beam_colour[" BEAMS_VALUE(MORK_LIGHT_SLOTS) "];\n"                                                   \
    /* One in each axis of a packed place. */                                                                          \
    "const uint BEAM_EACH = 0x010101u;\n"                                                                              \
    /* No place: the walk ends in the cell it is in. */                                                                \
    "const uint BEAM_OVER = 0xffffffffu;\n"                                                                            \
    /* The least open length, in voxels, that the walk begins past: a shorter one saves less than it costs. It is no   \
       margin before the point: a way that is open all along is lit without a walk. */                                 \
    "const float BEAM_WORTH = 4.0;\n"                                                                                  \
    /* The rules of `beam_clear`, below: how far past a plane a place on it is put, how far from a voxel's middle a    \
       place is surely in it, how much of the way is surely before the end, and the most moves. */                     \
    "const float BEAM_PAST = 6e-5;\n"                                                                                  \
    "const float BEAM_SURE = 0.4997;\n"                                                                                \
    "const float BEAM_BEFORE_END = 0.99998;\n"                                                                         \
    "const int BEAM_MOVES = 127;\n"
#define BEAMS_GLSL_HELPERS                                                                                             \
    "float beam_exit_time(int a, int orig, float e, float inv, int to) {\n"                                            \
    "  precise float face = float(a + orig + (inv > 0.0 ? to : 1 - to));\n"                                            \
    "  precise float time = (face - e) * inv;\n"                                                                       \
    "  return time;\n"                                                                                                 \
    "}\n"                                                                                                              \
    "void beam_advance(inout int a, inout int l, int orig, float e, float inv, float when, bool tie_wins) {\n"         \
    "  int sgn = inv > 0.0 ? 1 : -1;\n"                                                                                \
    "  int off = inv > 0.0 ? 1 : 0;\n"                                                                                 \
    "  while (l > 0) {\n"                                                                                              \
    "    precise float face = float(a + orig + off);\n"                                                                \
    "    precise float t = (face - e) * inv;\n"                                                                        \
    "    if (!(t < when || (tie_wins && t == when))) {\n"                                                              \
    "      break;\n"                                                                                                   \
    "    }\n"                                                                                                          \
    "    a += sgn;\n"                                                                                                  \
    "    l -= 1;\n"                                                                                                    \
    "  }\n"                                                                                                            \
    "}\n"
#define BEAMS_GLSL_SLANT                                                                                               \
    /* The quarter turns of the slant at a shut voxel of a box, 4 where the box keeps none there. */                   \
    "uint beam_slant(uint base, uint block, uint bit) {\n"                                                             \
    "  uint own = (beams[base + BEAM_SHAPES_AT + (block >> 1)] >> ((block & 1u) << 4)) & 0xffffu;\n"                   \
    "  if (own == 0u) { return 4u; }\n"                                                                                \
    "  uint at = base + BEAM_SLANTS_AT + (own - 1u) * BEAM_SHAPE_WORDS + (bit >> 5);\n"                                \
    "  uint within = bit & 31u;\n"                                                                                     \
    "  if (((beams[at] >> within) & 1u) == 0u) { return 4u; }\n"                                                       \
    "  return ((beams[at + 2u] >> within) & 1u) | (((beams[at + 4u] >> within) & 1u) << 1);\n"                         \
    "}\n"                                                                                                              \
    /* Whether `at` is on or over the slope of the slant in `voxel`. */                                                \
    "bool beam_over(ivec3 voxel, uint turns, vec3 at) {\n"                                                             \
    "  precise float up = at.y - float(voxel.y);\n"                                                                    \
    "  precise float far = (turns & 1u) != 0u ? at.x - float(voxel.x) : at.z - float(voxel.z);\n"                      \
    "  precise float back = 1.0 - far;\n"                                                                              \
    "  return (turns < 2u ? far : back) <= up;\n"                                                                      \
    "}\n"                                                                                                              \
    /* `Walk::passes`: whether the walk crosses the slant in `voxel` clear of its solid; never where none is. */       \
    "bool beam_passes(vec3 eye, vec3 point, vec3 per_unit, ivec3 voxel, ivec3 left, uint turns) {\n"                   \
    "  if (turns > 3u) { return false; }\n"                                                                            \
    "  ivec3 first = ivec3(floor(eye));\n"                                                                             \
    "  precise vec3 delta = point - eye;\n"                                                                            \
    "  int along = (turns & 1u) != 0u ? 0 : 2;\n"                                                                      \
    "  bool climbs = ((turns & 1u) != 0u ? per_unit.x > 0.0 : per_unit.z > 0.0) == (turns < 2u);\n"                    \
    "  int came = -1, goes = -1;\n"                                                                                    \
    "  float since = 0.0, when = 0.0;\n"                                                                               \
    "  if (voxel.x != first.x) { came = 0; since = beam_exit_time(voxel.x, 0, eye.x, per_unit.x, 0); }\n"              \
    "  if (voxel.y != first.y) {\n"                                                                                    \
    "    float ty = beam_exit_time(voxel.y, 0, eye.y, per_unit.y, 0);\n"                                               \
    "    if (came < 0 || ty > since) { came = 1; since = ty; }\n"                                                      \
    "  }\n"                                                                                                            \
    "  if (voxel.z != first.z) {\n"                                                                                    \
    "    float tz = beam_exit_time(voxel.z, 0, eye.z, per_unit.z, 0);\n"                                               \
    "    if (came < 0 || tz > since) { came = 2; since = tz; }\n"                                                      \
    "  }\n"                                                                                                            \
    "  if (came == 1 ? per_unit.y > 0.0 : came == along && !climbs) { return false; }\n"                               \
    "  precise vec3 enters = eye + delta * since;\n"                                                                   \
    "  if (came < 0 ? !beam_over(voxel, turns, eye) : came == 2 - along && !beam_over(voxel, turns, enters)) {\n"      \
    "    return false;\n"                                                                                              \
    "  }\n"                                                                                                            \
    "  if (left.x > 0) { goes = 0; when = beam_exit_time(voxel.x, 0, eye.x, per_unit.x, 1); }\n"                       \
    "  if (left.y > 0) {\n"                                                                                            \
    "    float ty = beam_exit_time(voxel.y, 0, eye.y, per_unit.y, 1);\n"                                               \
    "    if (goes < 0 || ty <= when) { goes = 1; when = ty; }\n"                                                       \
    "  }\n"                                                                                                            \
    "  if (left.z > 0) {\n"                                                                                            \
    "    float tz = beam_exit_time(voxel.z, 0, eye.z, per_unit.z, 1);\n"                                               \
    "    if (goes < 0 || tz <= when) { goes = 2; when = tz; }\n"                                                       \
    "  }\n"                                                                                                            \
    "  if (goes == 1 ? per_unit.y < 0.0 : goes == along && climbs) { return false; }\n"                                \
    "  precise vec3 leaves = eye + delta * when;\n"                                                                    \
    "  return goes < 0 ? beam_over(voxel, turns, point) : goes != 2 - along || beam_over(voxel, turns, leaves);\n"     \
    "}\n"
#define BEAMS_GLSL_START                                                                                               \
    /* A place in a box, packed a byte an axis: x lowest, then z, then y. */                                           \
    "uint beam_pack(vec3 at) {\n"                                                                                      \
    "  return uint(at.x) | uint(at.z) << 8 | uint(at.y) << 16;\n"                                                      \
    "}\n"                                                                                                              \
    /* The block that holds the place `at`. */                                                                         \
    "uint beam_block(uint at) {\n"                                                                                     \
    "  return (at >> 2 & 31u) + BEAM_BLOCKS * ((at >> 10 & 31u) + BEAM_BLOCKS * (at >> 18 & 31u));\n"                  \
    "}\n"                                                                                                              \
    /* Moves `at` from the box's centre voxel past the open part of the way, where that is worth a read. True when     \
       that is all of it: nothing on the way is shut. From the eye to itself there is no way to read by. */            \
    "bool beam_start(uint base, vec3 local, vec3 delta, inout uint at) {\n"                                            \
    "  if (dot(delta, delta) == 0.0) { return false; }\n"                                                              \
    "  vec3 size = abs(delta);\n"                                                                                      \
    "  uint face;\n"                                                                                                   \
    "  vec3 on;\n"                                                                                                     \
    "  if (size.x >= size.y && size.x >= size.z) { face = delta.x > 0.0 ? 0u : 1u; on = vec3(delta.yz, size.x); }\n"   \
    "  else if (size.y >= size.z) { face = delta.y > 0.0 ? 2u : 3u; on = vec3(delta.zx, size.y); }\n"                  \
    "  else { face = delta.z > 0.0 ? 4u : 5u; on = vec3(delta.xy, size.z); }\n"                                        \
    "  vec2 tile = min((on.xy / on.z + 1.0) * 0.5 * float(BEAM_TILES), vec2(float(BEAM_TILES - 1u)));\n"               \
    "  uint n = uint(tile.x) + BEAM_TILES * (uint(tile.y) + BEAM_TILES * face);\n"                                     \
    "  float ahead = float(beams[base + BEAM_AHEAD_AT + (n >> 2)] >> ((n & 3u) << 3) & 255u) / BEAM_A_VOXEL;\n"        \
    "  if (ahead < BEAM_WORTH) { return false; }\n"                                                                    \
    "  float when = ahead * inversesqrt(dot(delta, delta));\n"                                                         \
    "  if (when >= 1.0) { return true; }\n"                                                                            \
    "  vec3 there = local + delta * when;\n"                                                                           \
    "  vec3 off = abs(fract(there) - 0.5);\n"                                                                          \
    "  if (max(max(off.x, off.y), off.z) < BEAM_SURE) { at = beam_pack(there); }\n"                                    \
    "  return false;\n"                                                                                                \
    "}\n"                                                                                                              \
    /* What is at `at`: the cell the walk crosses in one move, the largest open one of a block, a 2-voxel sub-block    \
       and a voxel, by its edge less one, 0 too for a voxel that is shut; and the voxel's bit among its block's. */    \
    "struct BeamCell { uint inner; uint bit; bool shut; };\n"                                                          \
    "BeamCell beam_cell(uint base, uint at) {\n"                                                                       \
    "  uint block = beam_block(at);\n"                                                                                 \
    "  uint low = beams[base + 2u * block], high = beams[base + 2u * block + 1u];\n"                                   \
    /* Bits 0 and 1 of x, z and y are bits 0 and 3, 1 and 4, 2 and 5 of the voxel's number. */                         \
    "  uint two = at & 0x030303u;\n"                                                                                   \
    "  uint bit = ((two | two << 2) & 0x090909u) * 0x10204u >> 16 & 63u;\n"                                            \
    "  uint word = bit < 32u ? low : high;\n"                                                                          \
    "  uint inner = (word >> (bit & 24u) & 255u) == 0u ? 1u : 0u;\n"                                                   \
    "  inner = (low | high) == 0u ? 3u : inner;\n"                                                                     \
    "  return BeamCell(inner, bit, (word >> (bit & 31u) & 1u) != 0u);\n"                                               \
    "}\n"
#define BEAMS_GLSL_MOVE                                                                                                \
    /* The steps left on each axis from `voxel` to the voxel the walk ends in. */                                      \
    "ivec3 beam_left(vec3 point, vec3 delta, ivec3 voxel) {\n"                                                         \
    "  ivec3 left = ivec3(0);\n"                                                                                       \
    "  if (delta.x > 0.0) { left.x = max(0, int(ceil(point.x)) - 1 - voxel.x); }\n"                                    \
    "  else if (delta.x < 0.0) { left.x = max(0, voxel.x - int(floor(point.x))); }\n"                                  \
    "  if (delta.y > 0.0) { left.y = max(0, int(ceil(point.y)) - 1 - voxel.y); }\n"                                    \
    "  else if (delta.y < 0.0) { left.y = max(0, voxel.y - int(floor(point.y))); }\n"                                  \
    "  if (delta.z > 0.0) { left.z = max(0, int(ceil(point.z)) - 1 - voxel.z); }\n"                                    \
    "  else if (delta.z < 0.0) { left.z = max(0, voxel.z - int(floor(point.z))); }\n"                                  \
    "  return left;\n"                                                                                                 \
    "}\n"                                                                                                              \
    /* One move of the sim's walk in full, the loop body of `OpacityBox::walk`, from `voxel` out of the cell of edge   \
       `m` + 1 that it is in, with `left` steps to go. The place it comes to, BEAM_OVER when the walk ends in the      \
       cell. */                                                                                                        \
    "uint beam_move(ivec3 orig, vec3 eye, vec3 per_unit, ivec3 voxel, ivec3 left, int m) {\n"                          \
    "  int ax = voxel.x - orig.x, ay = voxel.y - orig.y, az = voxel.z - orig.z;\n"                                     \
    "  int lx = left.x, ly = left.y, lz = left.z;\n"                                                                   \
    /* The steps on each axis to its first voxel past the cell, and when the last is taken; an axis with fewer steps   \
       left stays in the cell. */                                                                                      \
    "  int exit_axis = -1, to_exit = 0;\n"                                                                             \
    "  float when = 0.0;\n"                                                                                            \
    "  int to = per_unit.x > 0.0 ? m + 1 - (ax & m) : (ax & m) + 1;\n"                                                 \
    "  if (to <= lx) {\n"                                                                                              \
    "    exit_axis = 0; to_exit = to; when = beam_exit_time(ax, orig.x, eye.x, per_unit.x, to);\n"                     \
    "  }\n"                                                                                                            \
    "  to = per_unit.y > 0.0 ? m + 1 - (ay & m) : (ay & m) + 1;\n"                                                     \
    "  if (to <= ly) {\n"                                                                                              \
    "    float ty = beam_exit_time(ay, orig.y, eye.y, per_unit.y, to);\n"                                              \
    "    if (exit_axis < 0 || ty <= when) { exit_axis = 1; to_exit = to; when = ty; }\n"                               \
    "  }\n"                                                                                                            \
    "  to = per_unit.z > 0.0 ? m + 1 - (az & m) : (az & m) + 1;\n"                                                     \
    "  if (to <= lz) {\n"                                                                                              \
    "    float tz = beam_exit_time(az, orig.z, eye.z, per_unit.z, to);\n"                                              \
    "    if (exit_axis < 0 || tz <= when) { exit_axis = 2; to_exit = to; when = tz; }\n"                               \
    "  }\n"                                                                                                            \
    "  if (exit_axis == 0) {\n"                                                                                        \
    "    if (m > 0) {\n"                                                                                               \
    "      beam_advance(ay, ly, orig.y, eye.y, per_unit.y, when, true);\n"                                             \
    "      beam_advance(az, lz, orig.z, eye.z, per_unit.z, when, true);\n"                                             \
    "    }\n"                                                                                                          \
    "    ax += per_unit.x > 0.0 ? to_exit : -to_exit;\n"                                                               \
    "  } else if (exit_axis == 1) {\n"                                                                                 \
    "    if (m > 0) {\n"                                                                                               \
    "      beam_advance(ax, lx, orig.x, eye.x, per_unit.x, when, false);\n"                                            \
    "      beam_advance(az, lz, orig.z, eye.z, per_unit.z, when, true);\n"                                             \
    "    }\n"                                                                                                          \
    "    ay += per_unit.y > 0.0 ? to_exit : -to_exit;\n"                                                               \
    "  } else if (exit_axis == 2) {\n"                                                                                 \
    "    if (m > 0) {\n"                                                                                               \
    "      beam_advance(ax, lx, orig.x, eye.x, per_unit.x, when, false);\n"                                            \
    "      beam_advance(ay, ly, orig.y, eye.y, per_unit.y, when, false);\n"                                            \
    "    }\n"                                                                                                          \
    "    az += per_unit.z > 0.0 ? to_exit : -to_exit;\n"                                                               \
    "  }\n"                                                                                                            \
    "  return exit_axis < 0 ? BEAM_OVER : uint(ax) | uint(az) << 8 | uint(ay) << 16;\n"                                \
    "}\n"

/* Whether light gets from beam `i`'s eye to `point`. The rules it keeps:
   - It goes through the voxels that the sim's walk goes through (`OpacityBox::walk`), so that nothing
     is drawn darker than the sim has it: from the eye's voxel a step a face the segment crosses, a tie
     stepping the highest axis first, a clear cell crossed in one move, and a slant shut only where the
     walk meets its solid (`Walk::passes`). The times that say so are the sim's to the last place: they
     are `precise`, so that no multiply and add are fused, and `beam_per_unit` rounds what they go by.
   - The inner loop, which nearly every move is made in, finds the next voxel from the place where the
     segment leaves the cell. It settles only what rounding cannot change: that place is put BEAM_PAST
     past the plane it is on, more than its own error, and taken only where it is within BEAM_SURE of
     its voxel's middle on the other axes and before BEAM_BEFORE_END of the way.
   - What the inner loop does not settle, a shut voxel, the end, a tie or nearly, `beam_move` works out
     as the sim does.
   - A move leaves a cell for good, and no axis has more than 42 steps to go, so 3 x 42 moves and a look
     at the last voxel are enough for any walk: BEAM_MOVES. A card whose arithmetic went astray would
     stop there too, and call the point lit.
   Its cost is the fragment stage's: few values live across the loop, and the box's bounds checked once
   before it. `core::world::cone`'s tests hold a copy of every statement, and try it against the sim's
   walk. */
#define BEAMS_GLSL_CLEAR                                                                                               \
    /* 1 over each axis, rounded as the sim has it: a card may give it a place off, and then steps a tie the other way,\
       into a wall. The digits of the two multiply to a power of 2, which 32 bits lose, and what is left is how far the\
       product is over it, twice in `over`: at most a half of `of` where the last place is right. */                   \
    "vec3 beam_per_unit(vec3 delta) {\n"                                                                               \
    "  precise vec3 per = 1.0 / delta;\n"                                                                              \
    "  ivec3 of = floatBitsToInt(delta) & 0x7fffff | 0x800000, by = floatBitsToInt(per) & 0x7fffff | 0x800000;\n"      \
    "  ivec3 over = of * by * 2;\n"                                                                                    \
    "  return intBitsToFloat(floatBitsToInt(per) + ivec3(lessThan(over, -of)) - ivec3(greaterThan(over, of)));\n"      \
    "}\n"                                                                                                              \
    "bool beam_clear(int i, vec3 point) {\n"                                                                           \
    "  vec3 eye = beam_eye[i].xyz;\n"                                                                                  \
    "  ivec3 orig = beam_origin[i].xyz;\n"                                                                             \
    "  vec3 corner = vec3(orig);\n"                                                                                    \
    "  if (ivec3(floor(eye)) - orig != ivec3(BEAM_REACH)) { return false; }\n"                                         \
    "  vec3 least = point - corner, most = point - (corner + float(BEAM_SIDE));\n"                                     \
    "  if (min(min(least.x, least.y), least.z) < 0.0 || max(max(most.x, most.y), most.z) > 0.0) { return false; }\n"   \
    "  precise vec3 delta = point - eye;\n"                                                                            \
    "  vec3 per_unit = beam_per_unit(delta);\n"                                                                        \
    "  bool up_x = per_unit.x > 0.0, up_y = per_unit.y > 0.0, up_z = per_unit.z > 0.0;\n"                              \
    "  uint up = (up_x ? 0xffu : 0u) | (up_z ? 0xff00u : 0u) | (up_y ? 0xff0000u : 0u);\n"                             \
    /* The eye from the box's corner, past the planes it is on the way it goes. */                                     \
    "  vec3 local = eye - corner;\n"                                                                                   \
    "  local = vec3(up_x ? local.x + BEAM_PAST : local.x - BEAM_PAST,\n"                                               \
    "               up_y ? local.y + BEAM_PAST : local.y - BEAM_PAST,\n"                                               \
    "               up_z ? local.z + BEAM_PAST : local.z - BEAM_PAST);\n"                                              \
    "  uint base = uint(beam_frame[i].w) * BEAM_WORDS;\n"                                                              \
    "  uint at = uint(BEAM_REACH) * BEAM_EACH;\n"                                                                      \
    "  if (beam_start(base, local, delta, at)) { return true; }\n"                                                     \
    /* From a cell's last voxel on an axis, the way it goes, to the plane it is left by. */                            \
    "  vec3 out_by = vec3(up_x ? corner.x + 1.0 : corner.x, up_y ? corner.y + 1.0 : corner.y,\n"                       \
    "                     up_z ? corner.z + 1.0 : corner.z);\n"                                                        \
    "  int moves = 0;\n"                                                                                               \
    "  while (moves < BEAM_MOVES) {\n"                                                                                 \
    /* Leave it its starting value, though nothing reads it: declared without one, the stage holds 84 registers in     \
       place of 64 on the reference machine's card, and every pixel slows (L-2FLNQGNOOXHDRXEO). */                     \
    "    BeamCell cell = BeamCell(0u, 0u, false);\n"                                                                   \
    "    float px = 0.0, py = 0.0, pz = 0.0;\n"                                                                        \
    "    while (moves < BEAM_MOVES) {\n"                                                                               \
    "      moves++;\n"                                                                                                 \
    "      cell = beam_cell(base, at);\n"                                                                              \
    "      if (cell.shut) { break; }\n"                                                                                \
    "      uint inner = cell.inner * BEAM_EACH;\n"                                                                     \
    "      uint last = up & inner | at & ~inner;\n"                                                                    \
    "      px = float(last & 255u) + out_by.x;\n"                                                                      \
    "      pz = float(last >> 8 & 255u) + out_by.z;\n"                                                                 \
    "      py = float(last >> 16 & 255u) + out_by.y;\n"                                                                \
    "      precise float tx = (px - eye.x) * per_unit.x;\n"                                                            \
    "      precise float ty = (py - eye.y) * per_unit.y;\n"                                                            \
    "      precise float tz = (pz - eye.z) * per_unit.z;\n"                                                            \
    "      float when = min(min(tx, ty), tz);\n"                                                                       \
    "      vec3 there = local + delta * when;\n"                                                                       \
    "      vec3 off = abs(fract(there) - 0.5);\n"                                                                      \
    "      if (!(when < BEAM_BEFORE_END)) { break; }\n"                                                                \
    /* The plane it leaves by is close by its nature; a second one, by the middle of the three, is a tie or nearly. */ \
    "      if (max(min(max(off.x, off.y), off.z), min(off.x, off.y)) > BEAM_SURE) { break; }\n"                        \
    "      at = beam_pack(there);\n"                                                                                   \
    "    }\n"                                                                                                          \
    /* The end, where no plane out of the cell lies before the point. */                                               \
    "    if (!cell.shut && !(up_x ? px < point.x : px > point.x) && !(up_y ? py < point.y : py > point.y)\n"           \
    "        && !(up_z ? pz < point.z : pz > point.z)) { return true; }\n"                                             \
    "    ivec3 voxel = ivec3(at & 255u, at >> 16 & 255u, at >> 8 & 255u) + orig;\n"                                    \
    "    ivec3 left = beam_left(point, delta, voxel);\n"                                                               \
    "    if (cell.shut\n"                                                                                              \
    "        && !beam_passes(eye, point, per_unit, voxel, left, beam_slant(base, beam_block(at), cell.bit))) {\n"      \
    "      return false;\n"                                                                                            \
    "    }\n"                                                                                                          \
    "    uint next = beam_move(orig, eye, per_unit, voxel, left, cell.shut ? 0 : int(cell.inner));\n"                  \
    "    if (next == BEAM_OVER) { return true; }\n"                                                                    \
    "    at = next;\n"                                                                                                 \
    "  }\n"                                                                                                            \
    "  return true;\n"                                                                                                 \
    "}\n"
/* How far outside the cone's angle a beam's light fades out, in cosines of the angle between the look and
   the direction to the point, shared with the core's widened actor-shade test (MORK_BEAM_EDGE_PER_MILLE):
   the sim's cone is hard-edged, so the picture's soft edge only adds light where the sim has none, and the
   picture is never darker for it. */
#define BEAM_EDGE_COSINE "(" BEAMS_VALUE(MORK_BEAM_EDGE_PER_MILLE) ".0 / 1000.0)"

/* The brightest level at `p` of the beams that add to its light there, in voxels from the camera's
   chunk's corner, nudged a 256th of a voxel out of the face it lies on along `normal`, so that the walk
   ends in the voxel in front, and for a coarse face also a 256th in, for the voxel behind, the brighter
   of the two taken; their colours gathered into `tint` and `most`. The first beam that reaches the point
   gathers the sky's light of hue `sky` and the blocks' before its own, at `levels`, unless the caller has.
   The level is drawn unrounded, the sim's rounded down, so the picture is never darker where the walks
   agree; past the cone's angle it fades over BEAM_EDGE_COSINE to nothing. */
#define BEAMS_GLSL_LIGHT                                                                                               \
    "const float BEAM_EDGE = " BEAM_EDGE_COSINE ";\n"                                                                  \
    /* Beam `i`'s level at `point`, relative to its frame, where it adds to `tint`, the light gathered so far,         \
       and its walk is clear; 0 elsewhere. */                                                                          \
    "float beam_at(int i, vec3 point, vec4 curve, vec2 levels, vec3 sky, inout vec3 tint,\n"                           \
    "              inout float most) {\n"                                                                              \
    "  vec3 to = point - beam_eye[i].xyz;\n"                                                                           \
    "  float apart = length(to);\n"                                                                                    \
    "  float range = beam_colour[i].w;\n"                                                                              \
    "  float short_of = apart * beam_look[i].w - dot(to, beam_look[i].xyz);\n"                                         \
    "  if (apart >= range || short_of > apart * BEAM_EDGE) {\n"                                                        \
    "    return 0.0;\n"                                                                                                \
    "  }\n"                                                                                                            \
    "  float fade = short_of <= 0.0 ? 1.0 : 1.0 - short_of / (apart * BEAM_EDGE);\n"                                   \
    "  float level = beam_eye[i].w * (1.0 - apart / range) * fade;\n"                                                  \
    "  if (level <= 0.0) {\n"                                                                                          \
    "    return 0.0;\n"                                                                                                \
    "  }\n"                                                                                                            \
    /* Not before a beam reaches the point: each hue is a power, and most pixels have no beam's light. */              \
    "  if (most == 0.0) {\n"                                                                                           \
    "    carried_tint(tint, most, curve, levels.x, sky);\n"                                                            \
    "    carried_tint(tint, most, curve, levels.y, vec3(1.0));\n"                                                      \
    "  }\n"                                                                                                            \
    "  return carried_shows(tint, curve, level, beam_colour[i].rgb) && beam_clear(i, point) ? level : 0.0;\n"          \
    "}\n"                                                                                                              \
    /* A coarse face stands for the cells on both sides of it and is as bright as the brightest of                     \
       them: each side's point has its own angle, range and walk, and the face the larger. */                          \
    "float beam_light(vec3 p, vec3 normal, bool coarse, vec4 curve, vec2 levels, vec3 sky, inout vec3 tint,\n"         \
    "                 inout float most) {\n"                                                                           \
    "  precise vec3 nudged = p + normal * (1.0 / 256.0);\n"                                                            \
    "  precise vec3 behind = p - normal * (1.0 / 256.0);\n"                                                            \
    "  float brightest = 0.0;\n"                                                                                       \
    "  for (int i = 0; i < beam_count.x; i++) {\n"                                                                     \
    "    precise vec3 frame = vec3(beam_frame[i].xyz);\n"                                                              \
    "    float level = beam_at(i, nudged - frame, curve, levels, sky, tint, most);\n"                                  \
    "    if (coarse) {\n"                                                                                              \
    "      level = max(level, beam_at(i, behind - frame, curve, levels, sky, tint, most));\n"                          \
    "    }\n"                                                                                                          \
    "    if (level > 0.0) {\n"                                                                                         \
    "      carried_tint(tint, most, curve, level, beam_colour[i].rgb);\n"                                              \
    "      brightest = max(brightest, level);\n"                                                                       \
    "    }\n"                                                                                                          \
    "  }\n"                                                                                                            \
    "  return brightest;\n"                                                                                            \
    "}\n"

typedef struct BeamLights {
    sg_buffer boxes;
    sg_buffer staging;
    sg_view boxes_view;
    /* The slots that hold a beam, and each one's beam as last given. */
    uint64_t live;
    MorkBeam beams[MORK_LIGHT_SLOTS];
} BeamLights;

/* Makes room on the GPU for every slot's box. False, after saying why on stderr, when the GPU
   refuses. */
bool beams_init(BeamLights *lights);

/* Among the frame's uploads, outside any pass, while a session is held, before the light slots'
   changes are taken: keeps every beam's pose and copies the boxes of the slots among `changed`
   that hold a beam. False, after saying why on stderr, when the core gives an error. */
bool beams_upload(BeamLights *lights, MorkCore *core, uint64_t changed);

/* The source of the part of a fragment stage after CARRIED_GLSL that walks the beams, with BEAMS_GLSL_SHADE
   where `shaded`, then `after`, written into `out`, `capacity` bytes long. Null, after saying why on stderr,
   when the source does not fit. */
const char *beams_shader(char *out, size_t capacity, bool shaded, const char *after);

/* The beams whose box `camera` may see in a picture `aspect` times as wide as it is tall. */
BeamUniforms beams_seen(const BeamLights *lights, const Camera *camera, float aspect);

#endif
