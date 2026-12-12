#ifndef MORK_CLIENT_BEAMS_H
#define MORK_CLIENT_BEAMS_H

#include <stdint.h>

#include "camera.h"
#include "mork_core.h"
#include "sokol_gfx.h"

/* The beams (slice/night DESIGN part 4): the GPU mirrors each light slot's beam box one to one in a
   storage buffer, copying through a staging buffer only the boxes of the slots the core names among
   the light slots' changes, and keeps every beam's pose as the core last gave it. Each frame the
   client lists the beams whose box meets the view, and the terrain's fragment stage walks each from
   its eye to the fragment through its box, as the sim's cone light does (`core::world::cone`). The
   mirror is sized for every slot at init (D-PSG42SGCEEZ762OS). GL only, as the terrain is. */

/* The storage buffer's binding in the terrain's fragment stage, past the carried lights'. */
#define BEAMS_BINDING 4

/* The frame's beams as the fragment stage takes them: one uniform block, laid out as BEAMS_GLSL_HEAD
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

/* The boxes' storage and the frame's beams, and how a fragment walks them; after CARRIED_GLSL, whose
   `carried_tint` it uses. `beam_clear` is the sim's walk (`OpacityBox::walk`): from the eye's voxel,
   a step a face the segment to the point crosses, the crossing times computed afresh from the voxel,
   a tie stepping the highest axis first, and a clear 4-voxel block (or, in the lean variant, a clear
   2-voxel sub-block inside an occupied 4-voxel block) crossed in one move to the voxel where the walk
   leaves it. Its times are `precise`, so that no multiply and add are fused into a time the sim's
   would not give. Split into parts joined at init (`beams_shader`), as C bounds the length of one
   string literal. */
#define BEAMS_GLSL_DECLS                                                                                               \
    "const int BEAM_SIDE = " BEAMS_VALUE(MORK_BEAM_BOX_SIDE) ";\n"                                                     \
    "const int BEAM_BLOCK = " BEAMS_VALUE(MORK_BEAM_BLOCK) ";\n"                                                       \
    "const int BEAM_BLOCKS = " BEAMS_VALUE(MORK_BEAM_BLOCKS_A_SIDE) ";\n"                                              \
    "const uint BEAM_WORDS = " BEAMS_VALUE(MORK_BEAM_BOX_WORDS) "u;\n"                                                 \
    "const uint BEAM_COARSE_AT = " BEAMS_VALUE(MORK_BEAM_VOXEL_WORDS) "u;\n"                                           \
    "layout(std430, binding = " BEAMS_VALUE(BEAMS_BINDING) ") readonly buffer Beams { uint beams[]; };\n"              \
    "uniform ivec4 beam_count;\n"                                                                                      \
    "uniform vec4 beam_eye[" BEAMS_VALUE(MORK_LIGHT_SLOTS) "];\n"                                                      \
    "uniform vec4 beam_look[" BEAMS_VALUE(MORK_LIGHT_SLOTS) "];\n"                                                     \
    "uniform ivec4 beam_frame[" BEAMS_VALUE(MORK_LIGHT_SLOTS) "];\n"                                                   \
    "uniform ivec4 beam_origin[" BEAMS_VALUE(MORK_LIGHT_SLOTS) "];\n"                                                  \
    "uniform vec4 beam_colour[" BEAMS_VALUE(MORK_LIGHT_SLOTS) "];\n"                                                   \
    "bool beam_bit(uint at) {\n"                                                                                       \
    "  return (beams[at >> 5] >> (at & 31u) & 1u) != 0u;\n"                                                            \
    "}\n"
#define BEAMS_GLSL_DEFAULT_HELPERS                                                                                     \
    "float beam_time(vec3 eye, vec3 per_unit, ivec3 sign_of, int axis, int at) {\n"                                    \
    "  precise float face = float(at + (sign_of[axis] > 0 ? 1 : 0));\n"                                                \
    "  precise float time = (face - eye[axis]) * per_unit[axis];\n"                                                    \
    "  return time;\n"                                                                                                 \
    "}\n"                                                                                                              \
    "bool beam_earlier(float a, int a_axis, float b, int b_axis) {\n"                                                  \
    "  return a < b || (a == b && a_axis > b_axis);\n"                                                                 \
    "}\n"
#define BEAMS_GLSL_CLEAR                                                                                               \
    "bool beam_clear(int i, vec3 eye, vec3 point) {\n"                                                                 \
    "  ivec3 voxel = ivec3(floor(eye));\n"                                                                             \
    "  precise vec3 per_unit = vec3(0.0);\n"                                                                           \
    "  ivec3 sign_of = ivec3(0), left = ivec3(0);\n"                                                                   \
    "  for (int axis = 0; axis < 3; axis++) {\n"                                                                       \
    "    precise float delta = point[axis] - eye[axis];\n"                                                             \
    "    per_unit[axis] = 1.0 / delta;\n"                                                                              \
    "    if (delta > 0.0) {\n"                                                                                         \
    "      sign_of[axis] = 1;\n"                                                                                       \
    "      left[axis] = max(0, int(ceil(point[axis])) - 1 - voxel[axis]);\n"                                           \
    "    } else if (delta < 0.0) {\n"                                                                                  \
    "      sign_of[axis] = -1;\n"                                                                                      \
    "      left[axis] = max(0, voxel[axis] - int(floor(point[axis])));\n"                                              \
    "    }\n"                                                                                                          \
    "  }\n"                                                                                                            \
    "  uint base = uint(beam_frame[i].w) * BEAM_WORDS;\n"                                                              \
    /* No walk takes more moves than the box has voxels across, three ways. */                                         \
    "  for (int moves = 0; moves < 3 * BEAM_SIDE; moves++) {\n"                                                        \
    "    ivec3 at = voxel - beam_origin[i].xyz;\n"                                                                     \
    "    if (any(lessThan(at, ivec3(0))) || any(greaterThanEqual(at, ivec3(BEAM_SIDE)))) {\n"                          \
    "      return false;\n"                                                                                            \
    "    }\n"                                                                                                          \
    "    ivec3 in_block = at / BEAM_BLOCK;\n"                                                                          \
    "    uint block = uint(in_block.x + BEAM_BLOCKS * (in_block.z + BEAM_BLOCKS * in_block.y));\n"                     \
    "    if (beam_bit((base + BEAM_COARSE_AT) * 32u + block)) {\n"                                                     \
    "      ivec3 within = at - in_block * BEAM_BLOCK;\n"                                                               \
    "      uint sub = uint((within.x >> 1) + 2 * ((within.z >> 1) + 2 * (within.y >> 1)));\n"                          \
    "      uint vox = uint((within.x & 1) + 2 * ((within.z & 1) + 2 * (within.y & 1)));\n"                             \
    "      uint bit = block * uint(BEAM_BLOCK * BEAM_BLOCK * BEAM_BLOCK) + sub * 8u + vox;\n"                          \
    "      if (beam_bit(base * 32u + bit)) {\n"                                                                        \
    "        return false;\n"                                                                                          \
    "      }\n"                                                                                                        \
    "      int next = -1;\n"                                                                                           \
    "      float when = 0.0;\n"                                                                                        \
    "      for (int axis = 0; axis < 3; axis++) {\n"                                                                   \
    "        float time = beam_time(eye, per_unit, sign_of, axis, voxel[axis]);\n"                                     \
    "        if (left[axis] > 0 && (next < 0 || beam_earlier(time, axis, when, next))) {\n"                            \
    "          next = axis;\n"                                                                                         \
    "          when = time;\n"                                                                                         \
    "        }\n"                                                                                                      \
    "      }\n"                                                                                                        \
    "      if (next < 0) {\n"                                                                                          \
    "        return true;\n"                                                                                           \
    "      }\n"                                                                                                        \
    "      voxel[next] += sign_of[next];\n"                                                                            \
    "      left[next] -= 1;\n"                                                                                         \
    "      continue;\n"                                                                                                \
    "    }\n"                                                                                                          \
    /* The steps on each axis to its first voxel past the block, and when the last is taken; an axis   \
       with fewer steps left stays in the block. */                                                                    \
    "    int exit_axis = -1, to_exit = 0;\n"                                                                           \
    "    float when = 0.0;\n"                                                                                          \
    "    for (int axis = 0; axis < 3; axis++) {\n"                                                                     \
    "      int to = sign_of[axis] > 0 ? (in_block[axis] + 1) * BEAM_BLOCK - at[axis]\n"                               \
    "                                 : at[axis] - in_block[axis] * BEAM_BLOCK + 1;\n"                                 \
    "      if (sign_of[axis] == 0 || to > left[axis]) {\n"                                                             \
    "        continue;\n"                                                                                              \
    "      }\n"                                                                                                        \
    "      float time = beam_time(eye, per_unit, sign_of, axis, voxel[axis] + (to - 1) * sign_of[axis]);\n"            \
    "      if (exit_axis < 0 || beam_earlier(time, axis, when, exit_axis)) {\n"                                        \
    "        exit_axis = axis;\n"                                                                                      \
    "        to_exit = to;\n"                                                                                          \
    "        when = time;\n"                                                                                           \
    "      }\n"                                                                                                        \
    "    }\n"                                                                                                          \
    "    if (exit_axis < 0) {\n"                                                                                       \
    "      return true;\n"                                                                                             \
    "    }\n"                                                                                                          \
    "    for (int axis = 0; axis < 3; axis++) {\n"                                                                     \
    "      while (axis != exit_axis && left[axis] > 0\n"                                                               \
    "             && beam_earlier(beam_time(eye, per_unit, sign_of, axis, voxel[axis]), axis, when, exit_axis)) {\n"   \
    "        voxel[axis] += sign_of[axis];\n"                                                                          \
    "        left[axis] -= 1;\n"                                                                                       \
    "      }\n"                                                                                                        \
    "    }\n"                                                                                                          \
    "    voxel[exit_axis] += to_exit * sign_of[exit_axis];\n"                                                          \
    "    left[exit_axis] -= to_exit;\n"                                                                                \
    "  }\n"                                                                                                            \
    "  return true;\n"                                                                                                 \
    "}\n"
/* The beams' brightest level at `p`, in voxels from the camera's chunk's corner, nudged a 256th of a
   voxel out of the face it lies on along `normal`, so that the walk ends in the voxel in front; their
   colours gathered into `tint` and `most`. The level is drawn unrounded, the sim's rounded down, so
   the picture is never darker where the walks agree. */
#define BEAMS_GLSL_LIGHT                                                                                               \
    "float beam_light(vec3 p, vec3 normal, vec4 curve, inout vec3 tint, inout float most) {\n"                         \
    "  float brightest = 0.0;\n"                                                                                       \
    "  for (int i = 0; i < beam_count.x; i++) {\n"                                                                     \
    "    precise vec3 point = p + normal * (1.0 / 256.0) - vec3(beam_frame[i].xyz);\n"                                 \
    "    vec3 to = point - beam_eye[i].xyz;\n"                                                                         \
    "    float apart = length(to);\n"                                                                                  \
    "    float range = beam_colour[i].w;\n"                                                                            \
    "    if (apart >= range || dot(to, beam_look[i].xyz) < apart * beam_look[i].w) {\n"                                \
    "      continue;\n"                                                                                                \
    "    }\n"                                                                                                          \
    "    float level = beam_eye[i].w * (1.0 - apart / range);\n"                                                       \
    "    if (level > 0.0 && beam_clear(i, beam_eye[i].xyz, point)) {\n"                                                \
    "      carried_tint(tint, most, curve, level, beam_colour[i].rgb);\n"                                              \
    "      brightest = max(brightest, level);\n"                                                                       \
    "    }\n"                                                                                                          \
    "  }\n"                                                                                                            \
    "  return brightest;\n"                                                                                            \
    "}\n"

/* The leaner walk (task/beam probe): fewer live values across the loop (box-relative `at` and `left`
   packed into two uints, `sign_of` dropped in favour of `per_unit`'s sign, `eye` and `origin` read
   from uniforms, bounds checked once before the loop, no dynamic vector indexing) and a 2-voxel
   middle level read from the same word as the voxel bit. Same walk as `OpacityBox::walk`. */
#define BEAMS_GLSL_LEAN_HELPERS                                                                                        \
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
#define BEAMS_GLSL_LEAN_CLEAR                                                                                          \
    "bool beam_clear(int i, vec3 point) {\n"                                                                           \
    "  vec3 eye = beam_eye[i].xyz;\n"                                                                                  \
    "  ivec3 orig = beam_origin[i].xyz;\n"                                                                             \
    "  ivec3 voxel = ivec3(floor(eye));\n"                                                                             \
    "  precise vec3 delta = point - eye;\n"                                                                            \
    "  precise vec3 per_unit = 1.0 / delta;\n"                                                                         \
    "  ivec3 left = ivec3(0);\n"                                                                                       \
    "  if (delta.x > 0.0) { left.x = max(0, int(ceil(point.x)) - 1 - voxel.x); }\n"                                    \
    "  else if (delta.x < 0.0) { left.x = max(0, voxel.x - int(floor(point.x))); }\n"                                  \
    "  if (delta.y > 0.0) { left.y = max(0, int(ceil(point.y)) - 1 - voxel.y); }\n"                                    \
    "  else if (delta.y < 0.0) { left.y = max(0, voxel.y - int(floor(point.y))); }\n"                                  \
    "  if (delta.z > 0.0) { left.z = max(0, int(ceil(point.z)) - 1 - voxel.z); }\n"                                    \
    "  else if (delta.z < 0.0) { left.z = max(0, voxel.z - int(floor(point.z))); }\n"                                  \
    "  ivec3 at0 = voxel - orig;\n"                                                                                    \
    "  ivec3 end_at = at0 + ivec3(delta.x > 0.0 ? left.x : -left.x,\n"                                                 \
    "                             delta.y > 0.0 ? left.y : -left.y,\n"                                                 \
    "                             delta.z > 0.0 ? left.z : -left.z);\n"                                                \
    "  if (any(lessThan(at0, ivec3(0))) || any(greaterThanEqual(at0, ivec3(BEAM_SIDE)))\n"                             \
    "      || any(lessThan(end_at, ivec3(0))) || any(greaterThanEqual(end_at, ivec3(BEAM_SIDE)))) {\n"                 \
    "    return false;\n"                                                                                              \
    "  }\n"                                                                                                            \
    "  uint p_at = uint(at0.x) | (uint(at0.y) << 8) | (uint(at0.z) << 16);\n"                                          \
    "  uint p_left = uint(left.x) | (uint(left.y) << 8) | (uint(left.z) << 16);\n"                                     \
    "  uint base = uint(beam_frame[i].w) * BEAM_WORDS;\n"                                                              \
    "  for (int moves = 0; moves < 3 * BEAM_SIDE; moves++) {\n"                                                        \
    "    int ax = int(p_at & 0xffu), ay = int((p_at >> 8) & 0xffu), az = int((p_at >> 16) & 0xffu);\n"                 \
    "    uint block = uint((ax >> 2) + BEAM_BLOCKS * ((az >> 2) + BEAM_BLOCKS * (ay >> 2)));\n"                        \
    "    int cell = 4;\n"                                                                                              \
    "    if (beam_bit((base + BEAM_COARSE_AT) * 32u + block)) {\n"                                                     \
    "      uint word = beams[base + (block << 1) + uint((ay >> 1) & 1)];\n"                                            \
    "      uint sub_bits = (word >> uint((((ax >> 1) & 1) | (az & 2)) << 3)) & 0xffu;\n"                               \
    "      if (sub_bits == 0u) {\n"                                                                                    \
    "        cell = 2;\n"                                                                                              \
    "      } else {\n"                                                                                                 \
    "        uint vox = uint((ax & 1) | ((az & 1) << 1) | ((ay & 1) << 2));\n"                                         \
    "        if (((sub_bits >> vox) & 1u) != 0u) {\n"                                                                  \
    "          return false;\n"                                                                                        \
    "        }\n"                                                                                                      \
    "        cell = 1;\n"                                                                                              \
    "      }\n"                                                                                                        \
    "    }\n"                                                                                                          \
    "    int lx = int(p_left & 0xffu), ly = int((p_left >> 8) & 0xffu), lz = int((p_left >> 16) & 0xffu);\n"           \
    "    int m = cell - 1, exit_axis = -1, to_exit = 0;\n"                                                             \
    "    float when = 0.0;\n"                                                                                          \
    "    int to = per_unit.x > 0.0 ? cell - (ax & m) : (ax & m) + 1;\n"                                                \
    "    if (to <= lx) {\n"                                                                                            \
    "      exit_axis = 0; to_exit = to; when = beam_exit_time(ax, orig.x, eye.x, per_unit.x, to);\n"                   \
    "    }\n"                                                                                                          \
    "    to = per_unit.y > 0.0 ? cell - (ay & m) : (ay & m) + 1;\n"                                                    \
    "    if (to <= ly) {\n"                                                                                            \
    "      float ty = beam_exit_time(ay, orig.y, eye.y, per_unit.y, to);\n"                                            \
    "      if (exit_axis < 0 || ty <= when) { exit_axis = 1; to_exit = to; when = ty; }\n"                             \
    "    }\n"                                                                                                          \
    "    to = per_unit.z > 0.0 ? cell - (az & m) : (az & m) + 1;\n"                                                    \
    "    if (to <= lz) {\n"                                                                                            \
    "      float tz = beam_exit_time(az, orig.z, eye.z, per_unit.z, to);\n"                                            \
    "      if (exit_axis < 0 || tz <= when) { exit_axis = 2; to_exit = to; when = tz; }\n"                             \
    "    }\n"                                                                                                          \
    "    if (exit_axis < 0) { return true; }\n"                                                                        \
    "    if (exit_axis == 0) {\n"                                                                                      \
    "      if (cell > 1) {\n"                                                                                          \
    "        beam_advance(ay, ly, orig.y, eye.y, per_unit.y, when, true);\n"                                           \
    "        beam_advance(az, lz, orig.z, eye.z, per_unit.z, when, true);\n"                                           \
    "      }\n"                                                                                                        \
    "      ax += per_unit.x > 0.0 ? to_exit : -to_exit; lx -= to_exit;\n"                                              \
    "    } else if (exit_axis == 1) {\n"                                                                               \
    "      if (cell > 1) {\n"                                                                                          \
    "        beam_advance(ax, lx, orig.x, eye.x, per_unit.x, when, false);\n"                                          \
    "        beam_advance(az, lz, orig.z, eye.z, per_unit.z, when, true);\n"                                           \
    "      }\n"                                                                                                        \
    "      ay += per_unit.y > 0.0 ? to_exit : -to_exit; ly -= to_exit;\n"                                              \
    "    } else {\n"                                                                                                   \
    "      if (cell > 1) {\n"                                                                                          \
    "        beam_advance(ax, lx, orig.x, eye.x, per_unit.x, when, false);\n"                                          \
    "        beam_advance(ay, ly, orig.y, eye.y, per_unit.y, when, false);\n"                                          \
    "      }\n"                                                                                                        \
    "      az += per_unit.z > 0.0 ? to_exit : -to_exit; lz -= to_exit;\n"                                              \
    "    }\n"                                                                                                          \
    "    p_at = uint(ax) | (uint(ay) << 8) | (uint(az) << 16);\n"                                                      \
    "    p_left = uint(lx) | (uint(ly) << 8) | (uint(lz) << 16);\n"                                                    \
    "  }\n"                                                                                                            \
    "  return true;\n"                                                                                                 \
    "}\n"
#define BEAMS_GLSL_LEAN_LIGHT                                                                                          \
    "float beam_light(vec3 p, vec3 normal, vec4 curve, inout vec3 tint, inout float most) {\n"                         \
    "  precise vec3 nudged = p + normal * (1.0 / 256.0);\n"                                                            \
    "  float brightest = 0.0;\n"                                                                                       \
    "  for (int i = 0; i < beam_count.x; i++) {\n"                                                                     \
    "    precise vec3 point = nudged - vec3(beam_frame[i].xyz);\n"                                                     \
    "    vec3 to = point - beam_eye[i].xyz;\n"                                                                         \
    "    float apart = length(to);\n"                                                                                  \
    "    float range = beam_colour[i].w;\n"                                                                            \
    "    if (apart >= range || dot(to, beam_look[i].xyz) < apart * beam_look[i].w) {\n"                                \
    "      continue;\n"                                                                                                \
    "    }\n"                                                                                                          \
    "    float level = beam_eye[i].w * (1.0 - apart / range);\n"                                                       \
    "    if (level > 0.0 && beam_clear(i, point)) {\n"                                                                 \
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

/* The source of the part of a fragment stage after CARRIED_GLSL that walks the beams, selected at
   shader compile time by MORK_BEAM_WALK (`default` or unset: the standing walk; `off`: walk and beam
   path compiled out; `lean`: fewer live values and a 2-voxel middle level), then `after`, written
   into `out`, `capacity` bytes long. Null, after saying why on stderr, when MORK_BEAM_WALK is unknown
   or the source does not fit. */
const char *beams_shader(char *out, size_t capacity, const char *after);

/* The beams whose box `camera` may see in a picture `aspect` times as wide as it is tall. */
BeamUniforms beams_seen(const BeamLights *lights, const Camera *camera, float aspect);

#endif
