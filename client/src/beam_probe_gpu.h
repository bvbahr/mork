#ifndef MORK_CLIENT_BEAM_PROBE_GPU_H
#define MORK_CLIENT_BEAM_PROBE_GPU_H

#include <stdint.h>

#include "beam_probe.h"
#include "beams.h"
#include "gpu.h"
#include "mork_core.h"
#include "sokol_gfx.h"

/* The beam probe on the GPU (beam_probe.h; `--beam-probe`, GL only): a counting build of the world's fragment
   stages, a read-and-write storage buffer a frame in a ring as deep as the GPU timer's, which each frame's
   atomics fill and which is read back as the frame's GPU time comes in, matched to it by the frame's number.
   One probe per process, as there is one frame loop. Without the probe the shader text and bindings are the
   shipped ones; the static source arrays and probe state still reserve space. */
#define BEAM_PROBE_BINDING 5

#define BEAM_PROBE_TEXT(x) #x
#define BEAM_PROBE_VALUE(x) BEAM_PROBE_TEXT(x)

/* Intercept the walk at beam_at's call, after the cone and range test, taking its exact pre-walk level.
   BEAMS_GLSL_LIGHT marks the point before each evaluation, even when only the back passes those tests.
   Neither fragment stage discards or writes depth; test depth before the atomics count the fragment. */
#define BEAM_PROBE_GLSL_WALK                                                                                           \
    "layout(early_fragment_tests) in;\n"                                                                               \
    "layout(std430, binding = " BEAM_PROBE_VALUE(BEAM_PROBE_BINDING) ") buffer Probe { uint probe[]; };\n"            \
    "float probe_bound[" BEAM_PROBE_VALUE(MORK_LIGHT_SLOTS) "];\n"                                                     \
    "float probe_actual[" BEAM_PROBE_VALUE(MORK_LIGHT_SLOTS) "];\n"                                                    \
    "uvec2 probe_points[" BEAM_PROBE_VALUE(MORK_LIGHT_SLOTS) "];\n"                                                    \
    "uvec2 probe_clear_points = uvec2(0u);\n"                                                                          \
    "int probe_side;\n"                                                                                                \
    "bool probe_walk(int i, vec3 point, float level) {\n"                                                              \
    "  bool clear = beam_clear(i, point);\n"                                                                           \
    "  probe_bound[i] = max(probe_bound[i], level);\n"                                                                 \
    "  probe_points[i][probe_side] = 1u;\n"                                                                            \
    "  if (clear) {\n"                                                                                                 \
    "    probe_actual[i] = max(probe_actual[i], level);\n"                                                             \
    "    probe_clear_points[probe_side]++;\n"                                                                          \
    "  }\n"                                                                                                            \
    "  return clear;\n"                                                                                                \
    "}\n"                                                                                                              \
    "#define beam_clear(i, point) probe_walk(i, point, level)\n"                                                       \
    "#define beam_light beam_light_plain\n"

/* The shipped light runs first. Count in the order the cull would walk: strongest bound first, taking the
   actual result into each running maximum. At entry the tint calls in the remainder of either shader have
   seen only carried lights, one call per colour run. Capture their level there too: the actor's `level`
   already includes sky and block light. The probe's first word is the own slot plus one, or zero for none. */
#define BEAM_PROBE_GLSL_LIGHT                                                                                          \
    "#undef beam_clear\n"                                                                                              \
    "#undef beam_light\n"                                                                                              \
    "int probe_bin(uint kind, int histogram, uint count) {\n"                                                         \
    "  int beams = int(count);\n"                                                                                      \
    "  return " BEAM_PROBE_VALUE(BEAM_PROBE_BIN_AT(int(kind), histogram, BEAM_PROBE_BIN(beams))) ";\n"                 \
    "}\n"                                                                                                              \
    "int probe_counter(uint kind, int counter) {\n"                                                                    \
    "  return " BEAM_PROBE_VALUE(BEAM_PROBE_COUNTER_AT(int(kind), counter)) ";\n"                                      \
    "}\n"                                                                                                              \
    "float probe_carried = 0.0;\n"                                                                                     \
    "void probe_tint(inout vec3 tint, inout float most, vec4 curve, float level, vec3 colour) {\n"                     \
    "  probe_carried = max(probe_carried, level);\n"                                                                   \
    "  carried_tint(tint, most, curve, level, colour);\n"                                                              \
    "}\n"                                                                                                              \
    "float beam_light(vec3 p, vec3 normal, bool coarse, vec4 curve, inout vec3 tint, inout float most) {\n"            \
    "  for (int i = 0; i < beam_count.x; i++) {\n"                                                                     \
    "    probe_bound[i] = 0.0;\n"                                                                                      \
    "    probe_actual[i] = 0.0;\n"                                                                                     \
    "    probe_points[i] = uvec2(0u);\n"                                                                               \
    "  }\n"                                                                                                            \
    "  vec3 run_tint = tint;\n"                                                                                        \
    "  float run_most = most;\n"                                                                                       \
    "  float run_level = probe_carried;\n"                                                                             \
    "  float result = beam_light_plain(p, normal, coarse, curve, tint, most);\n"                                       \
    "  uint kind = normal == vec3(0.0) ? " BEAM_PROBE_VALUE(BEAM_PROBE_ACTOR) "u : (coarse ? "                         \
    BEAM_PROBE_VALUE(BEAM_PROBE_COARSE) "u : " BEAM_PROBE_VALUE(BEAM_PROBE_FINE) "u);\n"                               \
    "  uint own = probe[0];\n"                                                                                         \
    "  uint attempted = 0u, clear = 0u, remote_attempted = 0u, remote_clear = 0u;\n"                                   \
    "  uvec2 points = uvec2(0u), skipped = uvec2(0u);\n"                                                              \
    "  bool own_attempted = false, own_clear = false;\n"                                                               \
    "  for (int i = 0; i < beam_count.x; i++) {\n"                                                                     \
    "    if (probe_points[i] == uvec2(0u)) {\n"                                                                        \
    "      continue;\n"                                                                                                \
    "    }\n"                                                                                                          \
    "    bool is_own = own == uint(beam_frame[i].w) + 1u;\n"                                                           \
    "    attempted++;\n"                                                                                               \
    "    points += probe_points[i];\n"                                                                                 \
    "    own_attempted = own_attempted || is_own;\n"                                                                   \
    "    remote_attempted += is_own ? 0u : 1u;\n"                                                                      \
    "    if (probe_actual[i] > 0.0) {\n"                                                                               \
    "      clear++;\n"                                                                                                 \
    "      own_clear = own_clear || is_own;\n"                                                                         \
    "      remote_clear += is_own ? 0u : 1u;\n"                                                                        \
    "    }\n"                                                                                                          \
    "  }\n"                                                                                                            \
    "  uint taken = 0u, skippable = 0u;\n"                                                                             \
    "  bool own_skippable = false;\n"                                                                                  \
    "  for (uint rank = 0u; rank < attempted; rank++) {\n"                                                             \
    "    int best = -1;\n"                                                                                             \
    "    for (int i = 0; i < beam_count.x; i++) {\n"                                                                   \
    "      if (probe_points[i] != uvec2(0u) && ((taken >> uint(i)) & 1u) == 0u\n"                                      \
    "          && (best < 0 || probe_bound[i] > probe_bound[best])) {\n"                                               \
    "        best = i;\n"                                                                                              \
    "      }\n"                                                                                                        \
    "    }\n"                                                                                                          \
    "    taken |= 1u << uint(best);\n"                                                                                 \
    "    float encoded = pow(brightness(curve, probe_bound[best]), 1.0 / GAMMA);\n"                                    \
    "    bool raises = probe_bound[best] > run_level || encoded > run_most\n"                                          \
    "      || any(greaterThan(beam_colour[best].rgb * encoded, run_tint));\n"                                          \
    "    if (!raises) {\n"                                                                                             \
    "      skippable++;\n"                                                                                             \
    "      skipped += probe_points[best];\n"                                                                           \
    "      own_skippable = own_skippable || own == uint(beam_frame[best].w) + 1u;\n"                                   \
    "    }\n"                                                                                                          \
    "    if (probe_actual[best] > 0.0) {\n"                                                                            \
    "      carried_tint(run_tint, run_most, curve, probe_actual[best], beam_colour[best].rgb);\n"                      \
    "      run_level = max(run_level, probe_actual[best]);\n"                                                          \
    "    }\n"                                                                                                          \
    "  }\n"                                                                                                            \
    "  atomicAdd(probe[probe_bin(kind, " BEAM_PROBE_VALUE(BEAM_PROBE_ATTEMPTED) ", attempted)], 1u);\n"                \
    "  atomicAdd(probe[probe_bin(kind, " BEAM_PROBE_VALUE(BEAM_PROBE_CLEAR) ", clear)], 1u);\n"                        \
    "  atomicAdd(probe[probe_bin(kind, " BEAM_PROBE_VALUE(BEAM_PROBE_SKIPPABLE) ", skippable)], 1u);\n"                \
    "  atomicAdd(probe[probe_bin(kind, " BEAM_PROBE_VALUE(BEAM_PROBE_REMOTE_ATTEMPTED) ", remote_attempted)], 1u);\n"  \
    "  atomicAdd(probe[probe_bin(kind, " BEAM_PROBE_VALUE(BEAM_PROBE_REMOTE_CLEAR) ", remote_clear)], 1u);\n"          \
    "  if (coarse) {\n"                                                                                                \
    "    atomicAdd(probe[probe_bin(kind, " BEAM_PROBE_VALUE(BEAM_PROBE_FRONT_ATTEMPTED) ", points.x)], 1u);\n"         \
    "    atomicAdd(probe[probe_bin(kind, " BEAM_PROBE_VALUE(BEAM_PROBE_FRONT_CLEAR) ", probe_clear_points.x)], 1u);\n" \
    "    atomicAdd(probe[probe_bin(kind, " BEAM_PROBE_VALUE(BEAM_PROBE_FRONT_SKIPPABLE) ", skipped.x)], 1u);\n"        \
    "    atomicAdd(probe[probe_bin(kind, " BEAM_PROBE_VALUE(BEAM_PROBE_BACK_ATTEMPTED) ", points.y)], 1u);\n"          \
    "    atomicAdd(probe[probe_bin(kind, " BEAM_PROBE_VALUE(BEAM_PROBE_BACK_CLEAR) ", probe_clear_points.y)], 1u);\n"  \
    "    atomicAdd(probe[probe_bin(kind, " BEAM_PROBE_VALUE(BEAM_PROBE_BACK_SKIPPABLE) ", skipped.y)], 1u);\n"         \
    "  }\n"                                                                                                            \
    "  if (own_attempted) {\n"                                                                                         \
    "    atomicAdd(probe[probe_bin(kind, " BEAM_PROBE_VALUE(BEAM_PROBE_REMOTE_WITH_OWN) ", remote_attempted)], 1u);\n" \
    "    atomicAdd(probe[probe_counter(kind, " BEAM_PROBE_VALUE(BEAM_PROBE_OWN_ATTEMPTED) ")], 1u);\n"                 \
    "  }\n"                                                                                                            \
    "  if (own_clear) {\n"                                                                                             \
    "    atomicAdd(probe[probe_counter(kind, " BEAM_PROBE_VALUE(BEAM_PROBE_OWN_CLEAR) ")], 1u);\n"                     \
    "  }\n"                                                                                                            \
    "  if (own_skippable) {\n"                                                                                         \
    "    atomicAdd(probe[probe_counter(kind, " BEAM_PROBE_VALUE(BEAM_PROBE_OWN_SKIPPABLE) ")], 1u);\n"                 \
    "  }\n"                                                                                                            \
    "  atomicAdd(probe[probe_counter(kind, " BEAM_PROBE_VALUE(BEAM_PROBE_FRAGMENTS) ")], 1u);\n"                       \
    "  return result;\n"                                                                                               \
    "}\n"                                                                                                              \
    "#define carried_tint probe_tint\n"

/* Adds the counters' view to a fragment stage's description at view slot `view`, when the probe is asked for. */
void beam_probe_declare(sg_shader_desc *description, int view);

/* Asks for the probe, before any pipeline is made: the world's fragment stages are then the counting ones
   (`beams_shader`), and bind the counters (beam_probe_view). */
void beam_probe_enable(void);
bool beam_probe_enabled(void);

/* Makes the counters' buffers, once the graphics context exists; true when the probe is not asked for. False,
   after saying why on stderr, when the GPU refuses or the backend is not GL. */
bool beam_probe_init(void);

/* The current frame's counters, for the fragment stages to bind; an empty view when the probe is not on. */
sg_view beam_probe_view(void);

/* Reads back and accounts the frame whose ring slot this one reuses, by the times `times` gpu_timer_begin
   returned, null when it returned none, then clears the slot. Outside any pass. */
void beam_probe_begin(const GpuTimes *times);

/* Notes that the frame draws its world with `seen` as `beams_seen` listed them for `camera` in a picture
   `aspect` times as wide as tall: counts the beams published, listed and those a conservative cone and view
   test would reject past the box and frustum test, and tells the counters the player's beam slot. Outside any
   pass, before the world's pass. */
void beam_probe_note(const BeamLights *lights, const Camera *camera, float aspect, const BeamUniforms *seen,
                     uint32_t player_actor);

/* A measured window opens: counts start afresh, as the GPU timer's results do. */
void beam_probe_restart(void);

/* Prints the ledger's lines, the frames still held counted unread. */
void beam_probe_report(void);

#endif
