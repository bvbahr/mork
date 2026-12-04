#ifndef MORK_CLIENT_CROWD_STAGE_H
#define MORK_CLIENT_CROWD_STAGE_H

#include <stdint.h>

#include "actors_render.h"
#include "crowd.h"
#include "gpu_timer.h"
#include "launch.h"
#include "mork_core.h"
#include "samples.h"

/* The windowed client's measurement of the actors: it lends the core a content block for the
   kinds, joins the server, opens a session whose block holds the crowd's table, and draws the
   crowd while it times the composer on the CPU and the actors on the GPU. Once the frames are
   measured it prints their rows, leaves, and is done. The blocks are the client's, and are freed
   only after the core is shut down. */

typedef enum {
    CROWD_JOIN,
    CROWD_MEASURE,
    CROWD_LEAVE,
    CROWD_DONE
} CrowdStep;

/* What a frame is timed by. The submit is the frame's graphics calls, with whatever the driver
   waits for in them; the frame runs from before the core's pump to the end of the pass, before
   the swap. */
typedef enum {
    CROWD_SCRIPT,
    CROWD_PUMP,
    CROWD_SUBMIT,
    CROWD_FRAME,
    CROWD_GPU_ACTORS,
    CROWD_GPU_GROUND,
    CROWD_MEASURES
} CrowdMeasure;

typedef struct CrowdStage {
    MorkCore *core;
    const Options *options;
    MorkSessionSpec spec;
    void *content_block;
    void *session_block;
    size_t session_bytes;
    CrowdStep step;
    bool ok;
    uint64_t deadline_ms;
    int64_t frame;
    Crowd crowd;
    ActorsRenderer renderer;
    Camera camera;
    GpuTimer timer;
    Samples samples[CROWD_MEASURES];
    /* The last frame's numbers, for the screen. */
    double shown[CROWD_MEASURES];
} CrowdStage;

/* Loads the kinds, sizes the session block and starts to connect, after the graphics are set up.
   False, after saying why on stderr, when anything refuses. */
bool crowd_stage_init(CrowdStage *stage, MorkCore *core, const Options *options, const MorkSettings *settings);
/* One frame, after the core's pump: the frame's work and its own pass. `began_ns` is when the
   frame began, on now_ns's clock. */
void crowd_stage_frame(CrowdStage *stage, uint64_t began_ns);
bool crowd_stage_done(const CrowdStage *stage);
/* After the core is shut down: the blocks go back to the heap. */
void crowd_stage_free(CrowdStage *stage);

#endif
