#ifndef MORK_CLIENT_GPU_H
#define MORK_CLIENT_GPU_H

#include <stddef.h>
#include <stdint.h>

/* Room for gpu_describe's text: the adapter's description is the longest part, and Direct3D's is at
   most 128 wide characters, three bytes each in UTF-8. */
constexpr size_t GPU_DESCRIPTION_BYTES = 512;

/* Writes into `out` what names the GPU that draws, its vendor, renderer and version, cut to
   `capacity`. Call once the graphics context exists. Where the adapter cannot be asked for, it says
   unknown instead of guessing. */
void gpu_describe(char *out, size_t capacity);
/* Prints the one line, starting `gpu `, that names the GPU that draws (gpu_describe), for the stamp
   of the run to pick up (tools/harness/src/stamp.rs). */
void gpu_report(void);

/* The GPU's time on each frame, and on named spans inside it, from the graphics API's timestamp
   queries. A frame's result comes in
   frames later, so the queries rotate through a ring deep enough that reading the oldest seldom
   finds it missing; a result not in when its query comes round again is dropped and counted,
   never waited for, so the timer never stalls the frame. One timer per process: there is one
   frame loop. */

/* Frames a timer query has to come back before its query is used again. A frame's result is
   usually in one or two frames later; four leaves room for a driver that queues more. A frame's
   times are read as the frame this many after it begins (gpu_timer_begin): the frames the GPU's
   figures trail the frame they are reported in by, which a profile names. */
constexpr int GPU_TIMER_RING = 4;

/* Call once the graphics context exists. False, after saying why, when the queries cannot be made;
   the other calls then do nothing. */
bool gpu_timer_init(void);
void gpu_timer_shutdown(void);

/* The parts of a frame the timer tells apart. The frame starts just after a pass that only clears
   the screen and ends with its last pass: a driver waits for the screen in the first call that
   draws to it, and a stamp taken before that wait would count the GPU's idling through it. All of
   the frame's GPU work, its uploads included, comes after that clear, so the frame holds all of
   it: work made before the clear can have the wait land inside it. */
typedef enum {
    GPU_SPAN_FRAME,
    GPU_SPAN_UPLOAD,
    GPU_SPAN_ACTORS,
    GPU_SPAN_TERRAIN,
    /* The look study's own (look.h), which its window prints apart from the core's timings. */
    GPU_SPAN_TUFTS,
    GPU_SPAN_SKY,
    GPU_SPAN_POST,
    /* The study's placed figures, inside the world's pass. */
    GPU_SPAN_FIGURES,
    GPU_SPANS
} GpuSpan;

/* A timed frame's spans: a span not begun and ended in that frame is not timed, and a frame whose
   GPU_SPAN_FRAME is not timed has no times. */
typedef struct GpuTimes {
    uint64_t ns[GPU_SPANS];
    bool timed[GPU_SPANS];
    /* The number of the frame these times are of (gpu_timer_frame), which a result that comes late is
       told by: it is not the frame that reads it. */
    uint64_t frame;
} GpuTimes;

/* Bracket a frame's GPU work, its spans all inside. Begin stores in `times`, and returns true, the
   GPU times of the frame that last used this slot of the ring, when its results have come in. */
bool gpu_timer_begin(GpuTimes *times);
void gpu_timer_end(void);
/* The number of the frame last begun, from 1, counting every frame gpu_timer_begin was called for, the
   untimed first included, and not restarted by gpu_timer_restart; 0 before the first, or with no timer.
   What ties something else counted in a frame to that frame's times, which arrive GPU_TIMER_RING frames
   later. */
uint64_t gpu_timer_frame(void);
/* Bracket a span inside the frame, once a frame at most; outside a timed frame they do nothing. */
void gpu_span_begin(GpuSpan span);
void gpu_span_end(GpuSpan span);

/* Frames whose result was not in by the time their query came round again, that the GPU could
   not time, or, once the timer is shut down, whose result was never read. The first frame is not
   among them: it is never timed (gpu.c says why). */
uint64_t gpu_timer_dropped(void);

/* Forgets the frames begun so far, read or not, and the count of those dropped, so that what follows
   counts only frames begun from here: a measured window opens. Call between frames. */
void gpu_timer_restart(void);

#endif
