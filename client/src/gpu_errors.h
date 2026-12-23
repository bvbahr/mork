#ifndef MORK_CLIENT_GPU_ERRORS_H
#define MORK_CLIENT_GPU_ERRORS_H

/* What the errors GL holds say of a make, read through a function so that a context that is lost or out
   of memory is tested without a GPU (terrain.c, actors_render.c). The codes are GL's, held equal to its own in gl.c. */

constexpr unsigned GPU_NO_ERROR = 0;
constexpr unsigned GPU_OUT_OF_MEMORY = 0x0505;
constexpr unsigned GPU_CONTEXT_LOST = 0x0507;

/* GL holds at most one flag of each kind of error, so a context still in error past this many reads is one that
   will not come clean. */
constexpr int GPU_ERROR_READS = 16;

/* glGetError, or a test's stand-in. */
typedef unsigned (*GpuErrorRead)(void);

/* The next error GL holds, glGetError's (gl.c), for the client's makes to read theirs through. */
unsigned gpu_next_error(void);

/* Reads the errors GL holds until none is left, setting `out_of_memory` for one that says so. False for a context
   that is lost or does not come clean, which a lost one may report at every read. */
bool gpu_errors_read(GpuErrorRead next, bool *out_of_memory);

/* Errors left over from earlier calls are not the next make's. False for a context a make cannot be judged on. */
bool gpu_errors_clear(GpuErrorRead next);

/* Whether the makes since the last clear are to be taken as failed: the GPU ran out of memory, or the context
   cannot say. */
bool gpu_errors_failed(GpuErrorRead next);

#endif
