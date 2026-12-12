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

/* The boxes' storage and the frame's beams, and how a fragment walks them; after CARRIED_GLSL, whose
   `carried_tint` it uses. `beam_clear` is the sim's walk (`OpacityBox::walk`): from the eye's voxel,
   a step a face the segment to the point crosses, the crossing times computed afresh from the voxel,
   a tie stepping the highest axis first, and a clear 4-voxel block, or a clear 2-voxel sub-block
   inside an occupied one, crossed in one move to the voxel where the walk leaves it. Its times are
   `precise`, so that no multiply and add are fused into a time the sim's would not give. The walk
   keeps few values live across its loop, as its cost is the fragment stage's: its position and steps
   left packed a byte an axis, no dynamic indexing of a vector, the box's bounds checked once before
   the loop, and a voxel's bit read from the word that holds its 2-voxel sub-block. Split into parts
   joined at init (`beams_shader`), as C bounds the length of one string literal. */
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
#define BEAMS_GLSL_CLEAR                                                                                               \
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
    /* No walk takes more moves than the box has voxels across, three ways. */                                         \
    "  for (int moves = 0; moves < 3 * BEAM_SIDE; moves++) {\n"                                                        \
    "    int ax = int(p_at & 0xffu), ay = int((p_at >> 8) & 0xffu), az = int((p_at >> 16) & 0xffu);\n"                 \
    "    uint block = uint((ax >> 2) + BEAM_BLOCKS * ((az >> 2) + BEAM_BLOCKS * (ay >> 2)));\n"                        \
    /* The edge of the cell the walk crosses in one move: a clear block, a clear sub-block, a voxel. */                \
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
    /* The steps on each axis to its first voxel past the cell, and when the last is taken; an axis   \
       with fewer steps left stays in the cell. */                                                                     \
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
/* How far outside the cone's angle a beam's light fades out, in cosines of the angle between the look and
   the direction to the point: the sim's cone is hard-edged, so the picture's soft edge only adds light
   where the sim has none, and the picture is never darker for it. */
#define BEAM_EDGE_COSINE "0.06"

/* The beams' brightest level at `p`, in voxels from the camera's chunk's corner, nudged a 256th of a
   voxel out of the face it lies on along `normal`, so that the walk ends in the voxel in front, and for
   a coarse face also a 256th in, for the voxel behind, the brighter of the two taken; their
   colours gathered into `tint` and `most`. The level is drawn unrounded, the sim's rounded down, so
   the picture is never darker where the walks agree; past the cone's angle it fades over BEAM_EDGE_COSINE
   to nothing. */
#define BEAMS_GLSL_LIGHT                                                                                               \
    "const float BEAM_EDGE = " BEAM_EDGE_COSINE ";\n"                                                                  \
    /* The exact strength used if the walk is clear, including the cone's soft edge. */                                \
    "float beam_strength(int i, vec3 point) {\n"                                                                             \
    "  vec3 to = point - beam_eye[i].xyz;\n"                                                                           \
    "  float apart = length(to);\n"                                                                                    \
    "  float range = beam_colour[i].w;\n"                                                                              \
    "  float short_of = apart * beam_look[i].w - dot(to, beam_look[i].xyz);\n"                                         \
    "  if (apart >= range || short_of > apart * BEAM_EDGE) {\n"                                                        \
    "    return 0.0;\n"                                                                                                \
    "  }\n"                                                                                                            \
    "  float fade = short_of <= 0.0 ? 1.0 : 1.0 - short_of / (apart * BEAM_EDGE);\n"                                   \
    "  return beam_eye[i].w * (1.0 - apart / range) * fade;\n"                                                         \
    "}\n"

/* The unsorted reference, also the diagnostic probe's walk-all path. */
#define BEAMS_GLSL_ALL(front, back)                                                                                    \
    "float beam_at(int i, vec3 point) {\n"                                                                             \
    "  float level = beam_strength(i, point);\n"                                                                       \
    "  return level > 0.0 && beam_clear(i, point) ? level : 0.0;\n"                                                    \
    "}\n"                                                                                                              \
    /* A coarse face stands for the cells on both sides of it and is as bright as the brightest of     \
       them: each side's point has its own angle, range and walk, and the face the larger. */                          \
    "float beam_light(vec3 p, vec3 normal, bool coarse, vec4 curve, float brightest,\n"                                 \
    "                 inout vec3 tint, inout float most) {\n"                                                          \
    "  precise vec3 nudged = p + normal * (1.0 / 256.0);\n"                                                            \
    "  precise vec3 behind = p - normal * (1.0 / 256.0);\n"                                                            \
    "  for (int i = 0; i < beam_count.x; i++) {\n"                                                                     \
    "    precise vec3 frame = vec3(beam_frame[i].xyz);\n"                                                              \
    front                                                                                                              \
    "    float level = beam_at(i, nudged - frame);\n"                                                                  \
    "    if (coarse) {\n"                                                                                              \
    back                                                                                                               \
    "      level = max(level, beam_at(i, behind - frame));\n"                                                          \
    "    }\n"                                                                                                          \
    "    if (level > 0.0) {\n"                                                                                         \
    "      carried_tint(tint, most, curve, level, beam_colour[i].rgb);\n"                                              \
    "      brightest = max(brightest, level);\n"                                                                       \
    "    }\n"                                                                                                          \
    "  }\n"                                                                                                            \
    "  return brightest;\n"                                                                                            \
    "}\n"

/* Select the strongest remaining positive bound, ties in list order. Save the two strengths, not just
   their maximum: either walk may be blocked. Test both encodings as well, so even adjacent levels whose
   pow rounds out of order cannot escape the bound. Leave a relative guard at close comparisons (zeros
   stay zero); a retained walk consumes exactly the stored strength, never a second approximation. */
#define BEAMS_GLSL_SKIP                                                                                                \
    "float beam_light(vec3 p, vec3 normal, bool coarse, vec4 curve, float brightest,\n"                                 \
    "                 inout vec3 tint, inout float most) {\n"                                                          \
    "  precise vec3 nudged = p + normal * (1.0 / 256.0);\n"                                                            \
    "  precise vec3 behind = p - normal * (1.0 / 256.0);\n"                                                            \
    "  vec2 sides[" BEAMS_VALUE(MORK_LIGHT_SLOTS) "];\n"                                                               \
    "  for (int i = 0; i < beam_count.x; i++) {\n"                                                                     \
    "    precise vec3 frame = vec3(beam_frame[i].xyz);\n"                                                              \
    "    sides[i].x = beam_strength(i, nudged - frame);\n"                                                              \
    "    sides[i].y = coarse ? beam_strength(i, behind - frame) : 0.0;\n"                                               \
    "  }\n"                                                                                                            \
    "  for (int rank = 0; rank < beam_count.x; rank++) {\n"                                                            \
    "    int best = -1;\n"                                                                                             \
    "    float bound = 0.0;\n"                                                                                         \
    "    for (int i = 0; i < beam_count.x; i++) {\n"                                                                   \
    "      float candidate = max(sides[i].x, sides[i].y);\n"                                                           \
    "      if (candidate > bound) { best = i; bound = candidate; }\n"                                                  \
    "    }\n"                                                                                                          \
    "    if (best < 0) { break; }\n"                                                                                   \
    "    vec2 pair = sides[best];\n"                                                                                   \
    "    sides[best] = vec2(0.0);\n"                                                                                   \
    "    vec3 colour = beam_colour[best].rgb;\n"                                                                       \
    "    const float guard = 1.0 + 1.0 / 1048576.0;\n"                                                                 \
    "    if (bound * guard <= brightest) {\n"                                                                          \
    "      float encoded = 0.0;\n"                                                                                     \
    "      vec3 channels = vec3(0.0);\n"                                                                               \
    "      carried_tint(channels, encoded, curve, pair.x, colour);\n"                                                   \
    "      if (coarse) { carried_tint(channels, encoded, curve, pair.y, colour); }\n"                                   \
    "      if (encoded * guard <= most && all(lessThanEqual(channels * guard, tint))) { continue; }\n"                 \
    "    }\n"                                                                                                          \
    "    precise vec3 frame = vec3(beam_frame[best].xyz);\n"                                                           \
    "    float level = pair.x > 0.0 && beam_clear(best, nudged - frame) ? pair.x : 0.0;\n"                             \
    "    if (pair.y > 0.0 && beam_clear(best, behind - frame)) { level = max(level, pair.y); }\n"                      \
    "    carried_tint(tint, most, curve, level, colour);\n"                                                             \
    "    brightest = max(brightest, level);\n"                                                                         \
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

/* The source of the part of a fragment stage after CARRIED_GLSL that walks the beams, then `after`,
   written into `out`, `capacity` bytes long. Null, after saying why on stderr, when the source does
   not fit. */
const char *beams_shader(char *out, size_t capacity, const char *after, bool reference);

/* The beams whose box `camera` may see in a picture `aspect` times as wide as it is tall. */
BeamUniforms beams_seen(const BeamLights *lights, const Camera *camera, float aspect);

#endif
