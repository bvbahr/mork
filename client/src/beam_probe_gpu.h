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
   The fragment stage keeps the shipped walk and the shipped light as they are and wraps them: its `beam_clear`
   records each walk's point, bound and result, and its `beam_light` runs the shipped light, then counts. The
   picture is the shipped one. One probe per process, as there is one frame loop; a run that does not ask for
   it pays nothing, its shaders and bindings being those of the shipped build. */

/* The counters' storage buffer's binding in the fragment stage, past the beams' (BEAMS_BINDING). */
#define BEAM_PROBE_BINDING 5

#define BEAM_PROBE_TEXT(x) #x
#define BEAM_PROBE_VALUE(x) BEAM_PROBE_TEXT(x)

/* The probe's part of a fragment stage that stands in for `beam_clear`'s: `beams_shader` defines the shipped
   walk as `beam_walk` for it. A walk is attempted where the shipped `beam_at` calls it, past its cone and range
   test; the strength it recomputes is that test's (BEAMS_GLSL_LIGHT's `beam_at`), the bound the walk cannot
   exceed, and a beam's bound over both of a coarse fragment's points is the larger. */
#define BEAM_PROBE_GLSL_WALK                                                                                           \
    "layout(std430, binding = " BEAM_PROBE_VALUE(BEAM_PROBE_BINDING) ") buffer Probe { uint probe[]; };\n"            \
    "float probe_bound[" BEAM_PROBE_VALUE(MORK_LIGHT_SLOTS) "];\n"                                                     \
    "float probe_actual[" BEAM_PROBE_VALUE(MORK_LIGHT_SLOTS) "];\n"                                                    \
    "int probe_points[" BEAM_PROBE_VALUE(MORK_LIGHT_SLOTS) "];\n"                                                      \
    "int probe_clear_points[" BEAM_PROBE_VALUE(MORK_LIGHT_SLOTS) "];\n"                                                \
    "bool beam_clear(int i, vec3 point) {\n"                                                                           \
    "  bool clear = beam_walk(i, point);\n"                                                                            \
    "  vec3 to = point - beam_eye[i].xyz;\n"                                                                           \
    "  float apart = length(to);\n"                                                                                    \
    "  float short_of = apart * beam_look[i].w - dot(to, beam_look[i].xyz);\n"                                         \
    "  float fade = short_of <= 0.0 ? 1.0 : 1.0 - short_of / (apart * " BEAM_EDGE_COSINE ");\n"                        \
    "  float level = beam_eye[i].w * (1.0 - apart / beam_colour[i].w) * fade;\n"                                       \
    "  probe_bound[i] = max(probe_bound[i], level);\n"                                                                 \
    "  probe_points[i] += 1;\n"                                                                                        \
    "  if (clear) {\n"                                                                                                 \
    "    probe_actual[i] = max(probe_actual[i], level);\n"                                                             \
    "    probe_clear_points[i] += 1;\n"                                                                                \
    "  }\n"                                                                                                            \
    "  return clear;\n"                                                                                                \
    "}\n"

/* The probe's part after the shipped light, which `beams_shader` defines as `beam_light_plain`: `beam_light`
   runs it and counts, in the order the cull would walk: beams sorted by their pre-walk bound, strongest first,
   each skippable where its bound is at most the running level, encoded strength and every tint channel, which
   start from the carried lights' (`tint` and `most` as the light was entered with) and take each earlier
   beam's actual result. The kind is read from the arguments: terrain passes a normal, actors do not. The own
   beam is the slot named in the buffer's first word plus one. */
#define BEAM_PROBE_GLSL_LIGHT                                                                                          \
    "const uint PROBE_BINS = " BEAM_PROBE_VALUE(BEAM_PROBE_BINS) "u;\n"                                                \
    "uint probe_bin(uint kind, int histogram, uint beams) {\n"                                                         \
    "  return 1u + kind * uint(" BEAM_PROBE_VALUE(BEAM_PROBE_KIND_WORDS) ") + uint(histogram) * PROBE_BINS\n"          \
    "    + min(beams, PROBE_BINS - 1u);\n"                                                                             \
    "}\n"                                                                                                              \
    "uint probe_counter(uint kind, int counter) {\n"                                                                   \
    "  return 1u + kind * uint(" BEAM_PROBE_VALUE(BEAM_PROBE_KIND_WORDS) ")\n"                                         \
    "    + " BEAM_PROBE_VALUE(BEAM_PROBE_HISTOGRAMS) "u * PROBE_BINS + uint(counter);\n"                               \
    "}\n"                                                                                                              \
    "float beam_light(vec3 p, vec3 normal, bool coarse, vec4 curve, inout vec3 tint, inout float most) {\n"            \
    "  for (int i = 0; i < beam_count.x; i++) {\n"                                                                     \
    "    probe_bound[i] = 0.0;\n"                                                                                      \
    "    probe_actual[i] = 0.0;\n"                                                                                     \
    "    probe_points[i] = 0;\n"                                                                                       \
    "    probe_clear_points[i] = 0;\n"                                                                                 \
    "  }\n"                                                                                                            \
    "  vec3 run_tint = tint;\n"                                                                                        \
    "  float run_most = most;\n"                                                                                       \
    "  float result = beam_light_plain(p, normal, coarse, curve, tint, most);\n"                                       \
    "  uint kind = normal == vec3(0.0) ? " BEAM_PROBE_VALUE(BEAM_PROBE_ACTOR) "u : (coarse ? "                         \
    BEAM_PROBE_VALUE(BEAM_PROBE_COARSE) "u : " BEAM_PROBE_VALUE(BEAM_PROBE_FINE) "u);\n"                               \
    "  uint own = probe[0];\n"                                                                                         \
    "  uint attempted = 0u, clear = 0u, remote_attempted = 0u, remote_clear = 0u, points = 0u, points_clear = 0u;\n"   \
    "  bool own_attempted = false, own_clear = false;\n"                                                               \
    "  for (int i = 0; i < beam_count.x; i++) {\n"                                                                     \
    "    if (probe_points[i] == 0) {\n"                                                                                \
    "      continue;\n"                                                                                                \
    "    }\n"                                                                                                          \
    "    bool is_own = own == uint(beam_frame[i].w) + 1u;\n"                                                           \
    "    attempted++;\n"                                                                                               \
    "    points += uint(probe_points[i]);\n"                                                                           \
    "    points_clear += uint(probe_clear_points[i]);\n"                                                               \
    "    own_attempted = own_attempted || is_own;\n"                                                                   \
    "    remote_attempted += is_own ? 0u : 1u;\n"                                                                      \
    "    if (probe_actual[i] > 0.0) {\n"                                                                               \
    "      clear++;\n"                                                                                                 \
    "      own_clear = own_clear || is_own;\n"                                                                          \
    "      remote_clear += is_own ? 0u : 1u;\n"                                                                        \
    "    }\n"                                                                                                          \
    "  }\n"                                                                                                            \
    "  uint taken = 0u, skippable = 0u;\n"                                                                             \
    "  bool own_skippable = false;\n"                                                                                  \
    "  float run_level = 0.0;\n"                                                                                       \
    "  for (uint rank = 0u; rank < attempted; rank++) {\n"                                                             \
    "    int best = -1;\n"                                                                                             \
    "    for (int i = 0; i < beam_count.x; i++) {\n"                                                                   \
    "      if (probe_points[i] > 0 && ((taken >> uint(i)) & 1u) == 0u && (best < 0 || probe_bound[i] > probe_bound[best])) {\n" \
    "        best = i;\n"                                                                                              \
    "      }\n"                                                                                                        \
    "    }\n"                                                                                                          \
    "    taken |= 1u << uint(best);\n"                                                                                 \
    "    float encoded = pow(brightness(curve, probe_bound[best]), 1.0 / GAMMA);\n"                                    \
    "    bool raises = probe_bound[best] > run_level || encoded > run_most\n"                                          \
    "      || any(greaterThan(beam_colour[best].rgb * encoded, run_tint));\n"                                          \
    "    if (!raises) {\n"                                                                                             \
    "      skippable++;\n"                                                                                             \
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
    "  atomicAdd(probe[probe_bin(kind, " BEAM_PROBE_VALUE(BEAM_PROBE_POINTS_ATTEMPTED) ", points)], 1u);\n"            \
    "  atomicAdd(probe[probe_bin(kind, " BEAM_PROBE_VALUE(BEAM_PROBE_POINTS_CLEAR) ", points_clear)], 1u);\n"          \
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
    "}\n"

/* Adds the counters' view to a fragment stage's description at view slot `view`, when the probe is asked for. */
void beam_probe_declare(sg_shader_desc *description, int view);

/* Asks for the probe, before any pipeline is made: the world's fragment stages are then the counting ones
   (`beams_shader`), and bind the counters (beam_probe_view). */
void beam_probe_enable(void);
bool beam_probe_enabled(void);

/* Makes the counters' buffers, once the graphics context exists; true when the probe is not asked for. False,
   after saying why on stderr, when the GPU refuses or the backend is not GL. */
bool beam_probe_init(void);
void beam_probe_shutdown(void);

/* The current frame's counters, for the fragment stages to bind; an empty view when the probe is not on. */
sg_view beam_probe_view(void);

/* Begins the frame gpu_timer_begin just numbered (gpu_timer_frame): reads back and accounts the frame whose
   ring slot this one reuses, by the times `times` that call returned, null when it returned none, then clears
   the slot. Outside any pass. */
void beam_probe_begin(const GpuTimes *times);

/* Notes that the frame draws its world with `seen` as `beams_seen` listed them for `camera` in a picture
   `aspect` times as wide as tall: counts the beams published, listed and those a conservative cone and view
   test would reject past the box and frustum test, and tells the counters the own beam's slot. Outside any
   pass, before the world's pass. */
void beam_probe_note(const BeamLights *lights, const Camera *camera, float aspect, const BeamUniforms *seen);

/* A measured window opens: counts start afresh, as the GPU timer's results do. */
void beam_probe_restart(void);

/* Prints the ledger's lines, the frames still held counted unread. */
void beam_probe_report(void);

#endif
