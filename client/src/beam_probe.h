#ifndef MORK_CLIENT_BEAM_PROBE_H
#define MORK_CLIENT_BEAM_PROBE_H

#include <stdint.h>

#include "gpu.h"

/* The beam probe's counting and accounting, apart from the GPU (task/beam, DESIGN.md `Remote beams`, step 1):
   what a diagnostic run (`--beam-probe`) counts about the beams a frame draws, to tell whether either of two
   cull opportunities is worth building before anything is. It changes no picture and is no acceptance run:
   its fragment stage counts with atomics, which cost time themselves (beam_probe_gpu.h).

   Per fragment the shader counts, for each of three kinds (fine terrain, coarse terrain, actors), histograms
   of how many beams did something at it, a beam counted once however many of a coarse fragment's two points it
   walks to (unique), or once a point (points). The CPU counts, a frame, the beams published, listed
   (beams_seen's box and frustum test) and those a conservative cone and view test would reject beyond it.
   Each frame's counts are tied to its GPU times by the frame's number (gpu_timer_frame), which arrive
   GPU_TIMER_RING frames later or never, so that a frame's counts never sit beside another's time. */

/* The histograms' bins: 0 to BEAM_PROBE_BINS - 2 beams, and the last that many or more. */
#define BEAM_PROBE_BINS 17

/* The kinds of fragment counted apart. */
#define BEAM_PROBE_FINE 0
#define BEAM_PROBE_COARSE 1
#define BEAM_PROBE_ACTOR 2
#define BEAM_PROBE_KINDS 3

/* The histograms of a kind. Unique beams: those that attempted a walk (a beam whose cone and range test passed
   at one of the fragment's points), those whose walk was clear with a positive level, and those whose attempt
   the cull could skip, in the proposed order: beams sorted by their pre-walk bound, strongest first, each
   skipped where its bound can raise none of the running level, encoded strength and tint channels, which start
   from what the carried lights gave and take each earlier beam's actual result. The others' (remote) attempts
   and clear walks apart from the own beam's, and the others' attempts at the fragments where the own beam
   attempts too (so that the combined overlap is kept, not only the splits). Per point evaluation: the
   same three counts, a coarse fragment evaluating the front and back points separately. */
#define BEAM_PROBE_ATTEMPTED 0
#define BEAM_PROBE_CLEAR 1
#define BEAM_PROBE_SKIPPABLE 2
#define BEAM_PROBE_REMOTE_ATTEMPTED 3
#define BEAM_PROBE_REMOTE_CLEAR 4
#define BEAM_PROBE_REMOTE_WITH_OWN 5
#define BEAM_PROBE_FRONT_ATTEMPTED 6
#define BEAM_PROBE_FRONT_CLEAR 7
#define BEAM_PROBE_FRONT_SKIPPABLE 8
#define BEAM_PROBE_BACK_ATTEMPTED 9
#define BEAM_PROBE_BACK_CLEAR 10
#define BEAM_PROBE_BACK_SKIPPABLE 11
#define BEAM_PROBE_HISTOGRAMS 12

/* The counters of a kind: the fragments a beam light was asked for, and those where the own beam attempted a
   walk, walked it clear, and had it skippable. */
#define BEAM_PROBE_FRAGMENTS 0
#define BEAM_PROBE_OWN_ATTEMPTED 1
#define BEAM_PROBE_OWN_CLEAR 2
#define BEAM_PROBE_OWN_SKIPPABLE 3
#define BEAM_PROBE_COUNTERS 4

/* The words of the GPU's counters: one for the own beam's light slot plus one (0 for none), then each kind's
   histograms, bin by bin, and its counters. */
#define BEAM_PROBE_KIND_WORDS (BEAM_PROBE_HISTOGRAMS * BEAM_PROBE_BINS + BEAM_PROBE_COUNTERS)
#define BEAM_PROBE_WORDS (1 + BEAM_PROBE_KINDS * BEAM_PROBE_KIND_WORDS)

/* Shared with GLSL, including the overflow bin. */
#define BEAM_PROBE_BIN(beams) ((beams) < BEAM_PROBE_BINS ? (beams) : BEAM_PROBE_BINS - 1)

/* The word of `kind`'s histogram `histogram` at `bin`, and of its counter. */
#define BEAM_PROBE_BIN_AT(kind, histogram, bin)                                                                        \
    (1 + (kind) * BEAM_PROBE_KIND_WORDS + (histogram) * BEAM_PROBE_BINS + (bin))
#define BEAM_PROBE_COUNTER_AT(kind, counter)                                                                           \
    (1 + (kind) * BEAM_PROBE_KIND_WORDS + BEAM_PROBE_HISTOGRAMS * BEAM_PROBE_BINS + (counter))

/* A frame's terrain GPU time above which it is a slow frame: the terrain's share (D-CBCY4M2MH23FPM7A). */
constexpr uint64_t BEAM_PROBE_SLOW_NS = 7'000'000;

/* One frame's counts, as read back. */
typedef struct BeamProbeFrame {
    /* Window membership follows the probe even without a timer. */
    uint64_t sequence;
    /* The frame's number (gpu_timer_frame); 0 when the timer is not running. */
    uint64_t number;
    /* Whether the world was drawn in it: a frame that drew none counted nothing. */
    bool drawn;
    uint32_t published;
    uint32_t listed;
    uint32_t cone_rejected;
    uint32_t words[BEAM_PROBE_WORDS];
} BeamProbeFrame;

/* The frames counted together: those whose GPU time matched and was over the share (slow) or not (fast), and
   those whose time did not match, dropped, forgotten by a window's restart or never taken. */
enum { BEAM_PROBE_SLOW, BEAM_PROBE_FAST, BEAM_PROBE_UNMATCHED, BEAM_PROBE_CLASSES };

typedef struct BeamProbeClass {
    uint64_t frames;
    uint64_t published;
    uint64_t listed;
    uint64_t cone_rejected;
    /* The terrain's GPU time summed over the frames that have one. */
    uint64_t terrain_ns;
    uint64_t words[BEAM_PROBE_WORDS];
} BeamProbeClass;

typedef struct BeamProbeLedger {
    BeamProbeClass classes[BEAM_PROBE_CLASSES];
    /* Frames that drew no world; frames from before the window opened, whose times its restart forgot; and
       frames still held, unread, when the run ended. */
    uint64_t undrawn;
    uint64_t earlier;
    uint64_t unread;
} BeamProbeLedger;

/* Adds `frame` to the ledger by its times: `times`, null when the frame's came in none, is the frame's when
   it is of the same frame number and its terrain span was timed. */
void beam_probe_account(BeamProbeLedger *ledger, const BeamProbeFrame *frame, const GpuTimes *times);

/* The axis-aligned box that holds every point a beam lights where the shader draws its light: the sector of
   the sphere of `range_m` about `eye` (metres, anywhere the caller likes) within `cos_half` of `look`, widened
   by the shader's soft edge, `soft_cosine` of the cosine of the angle (beams.h's BEAM_EDGE_COSINE), and by
   `margin_m` on every side. A soft edge reaching a cosine of 0 or below holds the whole sphere. */
void beam_probe_cone_box(const float eye[3], const float look[3], float cos_half, float range_m, float soft_cosine,
                         float margin_m, float low[3], float high[3]);

/* The ledger's lines on stdout, after the run's other figures. */
void beam_probe_print(const BeamProbeLedger *ledger);

#endif
