#ifndef MORK_CLIENT_GPU_H
#define MORK_CLIENT_GPU_H

#include <stdint.h>

/* Prints the one line, starting `gpu `, that names the GPU that draws, for the stamp of the run to
   pick up (scripts/stamp.sh). Call once the graphics context exists. Where the adapter cannot be
   asked for, the line says unknown instead of guessing. */
void gpu_report(void);

/* The GPU's time on each frame, from the graphics API's timer queries. A frame's result comes in
   frames later, so the queries rotate through a ring deep enough that reading the oldest seldom
   finds it missing; a result not in when its query comes round again is dropped and counted,
   never waited for, so the timer never stalls the frame. One timer per process: there is one
   frame loop. */

/* Call once the graphics context exists. False, after saying why, when the queries cannot be made;
   the other calls then do nothing. */
bool gpu_timer_init(void);
void gpu_timer_shutdown(void);

/* Bracket a frame's GPU work. Begin stores in `elapsed_ns`, and returns true, the GPU time of the
   frame that last used this query, when its result has come in. */
bool gpu_timer_begin(uint64_t *elapsed_ns);
void gpu_timer_end(void);

/* Frames whose result was not in by the time their query came round again, that the GPU could
   not time, or, once the timer is shut down, whose result was never read. The first frame is not
   among them: it is never timed (gpu.c says why). */
uint64_t gpu_timer_dropped(void);

#endif
