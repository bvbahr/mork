#ifndef MORK_CLIENT_LOOK_TOUR_H
#define MORK_CLIENT_LOOK_TOUR_H

/* The look study's cost tour (task/look-study, never merged): with MORK_LOOK_TOUR=<file> the client keeps one
   visit, stands the camera at each of the file's samples in turn, waits for the view to rest, and prints what
   the GPU took over the sample's frames. It runs with the look or without it (MORK_LOOK).

   The file's lines: `frames <timed> <warm>`, then a sample a line,
   `sample <label> <figures file, or -> <drawn 0|1> <torch 0|1> <eye x y z> <target x y z>`.
   With MORK_LOOK_TOUR_SHOTS=<folder> each sample's last picture is saved there as <label>.png. */

#include "camera.h"
#include "gpu.h"
#include "mork_core.h"

bool look_tour_on(void);
/* Whether every sample is taken, or the tour gave up. */
bool look_tour_done(void);
/* Whether the sample at hand keeps the carried lights: one without has no torch, held or drawn. */
bool look_tour_torch(void);
/* Places `camera` for the sample at hand. */
void look_tour_place(Camera *camera);
void look_tour_times(const GpuTimes *times);
/* At a frame's end, `ready` when the look holds back nothing: returns the file this frame's picture is to be
   saved as, or null. */
const char *look_tour_step(const MorkView *view, bool ready, bool held, MorkCore *core, const MorkContent *content);

#endif
