#ifndef MORK_CLIENT_MEASURE_H
#define MORK_CLIENT_MEASURE_H

#include <stdint.h>

#include "mork_core.h"

/* The measured window of a content whose last viewpoint carries `measure` (MorkViewSettings): the
   span of frames a trial's figures are read over. It waits until the camera holds that viewpoint and
   every chunk within the view distance is held and meshed, then for the warm-up; then it clears the
   core's timings, the GPU timer's frames and its own count, so every figure covers the same frames,
   and prints `mark measure-open`. It closes after `window_ms` and `least_frames` frames, whichever is
   later, or at `longest_ms` short of its frames, and prints

     window: <frames> frames over <ms> ms, <fps> fps; process cpu <ms> ms; view <resident>/<meshed>/<chunks>
       chunks at open, <resident>/<meshed>/<chunks> at close, <pages> live pages, <runs> runs drawn[; not whole
       at close][; short of <n> frames]

   on one line. Memory is not in it: the blocks are frozen when they are made (D-PSG42SGCEEZ762OS),
   not over a window, so every visit, measured or not, says it once as it ends (report_memory). The
   live pages are every mesh page the core holds, seen or not; the runs drawn are the terrain
   renderer's own count for the window's last frame (terrain.h), the load it drew. A
   view never whole within `longest_ms` of the camera's arrival closes it unopened:
     window: none, the view was not whole in <ms> ms; view <resident>/<meshed>/<chunks> chunks
   Its close ends the visit (window_main.c), and the harness reads a short, unopened or not whole
   window as a void run (tools/harness/src/report.rs, frames.rs). */

typedef enum MeasureStage {
    /* The content measures no viewpoint. */
    MEASURE_OFF,
    /* Until the camera holds the measured viewpoint with the view whole. */
    MEASURE_WAITING,
    MEASURE_WARMING,
    /* The warm-up is over: the window opens as the next frame begins. */
    MEASURE_OPENING,
    MEASURE_OPEN,
    MEASURE_CLOSED,
    /* Closed without opening: the view was never whole in time. */
    MEASURE_UNOPENED,
} MeasureStage;

typedef struct Measure {
    MorkMeasure limits;
    MeasureStage stage;
    /* Whether and when the camera reached the viewpoint. */
    bool arrived;
    uint64_t arrived_ns;
    /* When the warm-up began, or the window opened, by the stage. */
    uint64_t since_ns;
    /* Frames begun since the window opened. */
    uint64_t frames;
    /* The process's CPU when the window opened, when the system said. */
    uint64_t cpu_ns;
    bool cpu_known;
    /* The view within the view distance as the warm-up ended, the frame before the window opened:
       held, meshed, and all of it. */
    uint32_t open_resident;
    uint32_t open_meshed;
    uint32_t open_chunks;
    /* A standing carrier builds its flashlight's opacity box before `measure-open` clears timings;
       kept here so window close can report `cone-job` when no cone job ran inside the window. */
    MorkText pre_window_cone;
} Measure;

/* Whether every chunk within the view distance is held and meshed. */
bool measure_view_whole(const MorkWorldStats *world);

void measure_init(Measure *measure, const MorkViewSettings *view);

/* Whether the visit stays for the window: the content measures a viewpoint, and its window has not
   closed. */
bool measure_holds(const Measure *measure);

/* As a frame begins at `now_ns`, before any of its timings is counted: opens the window the last
   frame's end found warm, and counts the frame in an open one. True when the window opened with
   this frame, whose interval since the last runs from outside the window. */
bool measure_frame_begin(Measure *measure, MorkCore *core, uint64_t now_ns);

/* As a frame ends: `at_viewpoint` when the camera holds the measured viewpoint, `view` the frame's,
   `runs_drawn` the terrain renderer's count of the runs it drew in it. True when an open window
   closed with this frame, after printing its `window:` line; the caller then prints the figures it
   covers. A window that closes unopened prints its line and returns
   false: it covers no figures, and the run's end prints the whole run's. */
bool measure_frame_end(Measure *measure, bool at_viewpoint, const MorkView *view, uint32_t runs_drawn);

/* Prints the pre-window `cone-job` summary kept before `measure-open` cleared timings, when no cone
   job ran inside the window itself. */
void measure_report_pre_window(const Measure *measure, MorkCore *core);

#endif
