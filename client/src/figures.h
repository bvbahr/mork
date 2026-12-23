#ifndef MORK_CLIENT_FIGURES_H
#define MORK_CLIENT_FIGURES_H

/* The debug text's figures: what the core's frame rows say of the recent window, as the lines the
   text draws, made here so that what they say can be tested without a core (unit-test). The
   compact lines are for play, the table for a closer look; a level (MorkDebugLevel) says which the
   text shows, and the key steps it. */

#include <stddef.h>

#include "mork_core.h"

/* The timings the figures read, by their place in figures_timings: the frame, the main thread's
   systems, the GPU's spans and the workers' jobs. */
typedef enum {
    FIGURE_INTERVAL,
    FIGURE_CPU,
    FIGURE_PUMP,
    FIGURE_ACTORS_PUMP,
    FIGURE_VISIT,
    FIGURE_ACTORS_SCRIPT,
    FIGURE_UPLOAD,
    FIGURE_ACTORS_UPLOAD,
    FIGURE_DRAW,
    FIGURE_UI,
    FIGURE_UI_SCRIPT,
    FIGURE_GPU,
    FIGURE_GPU_TERRAIN,
    FIGURE_GPU_ACTORS,
    FIGURE_GPU_UPLOAD,
    FIGURE_MESH,
    FIGURE_COLUMN,
    FIGURE_LIGHT,
    FIGURES
} Figure;

/* The MorkTiming code of each figure, by its place, as mork_core_recent_frames takes them. */
extern const uint32_t figures_timings[FIGURES];

/* What the figures are made from: the recent window's timings by Figure, and its heap. */
typedef struct {
    uint32_t window_ms;
    MorkRecent timings[FIGURES];
    MorkRecentHeap heap;
} FigureWindow;

/* The longest figure line, with its NUL. */
constexpr size_t FIGURE_LINE_BYTES = 160;
/* The most lines a shape has: the table's, which fills them. */
constexpr int FIGURE_LINES = 21;

/* The lines of one shape, made at the text's cadence and drawn each frame until the next. Past
   FIGURE_LINES a line is left out, and so is what would be added to it. */
typedef struct {
    int count;
    bool full;
    char line[FIGURE_LINES][FIGURE_LINE_BYTES];
} FigureLines;

/* The two compact lines: the frame rate, the frame's interval, CPU and GPU, the heap a frame and
   the resident bytes; then the window's four worst systems by their worst frame. */
void figures_compact(const FigureWindow *window, FigureLines *out);
/* The table: a row a timing with its mean and worst a frame, the systems under their frame's CPU
   or GPU, the jobs with their count, then the heap and the resident bytes. */
void figures_table(const FigureWindow *window, FigureLines *out);

/* Whether the figures are made anew at `now_ns`: when asked for (`forced`, as a level just
   changed), when never made (`made_ns` 0), or once `redraw_ms` have passed since they were. */
bool figures_due(uint64_t now_ns, uint64_t made_ns, uint32_t redraw_ms, bool forced);

/* The level the key steps `level` to through the content's cycle (`text`), round again from its
   last; a level outside it, as a scripted run's may be, steps to its first. */
MorkDebugLevel debug_level_next(const MorkDebugText *text, MorkDebugLevel level);
/* Whether `level` shows the state lines, which of the figures' shapes, if any, and the visit's
   log, which gives way to the table. */
bool debug_level_shows_state(MorkDebugLevel level);
bool debug_level_shows_compact(MorkDebugLevel level);
bool debug_level_shows_table(MorkDebugLevel level);
bool debug_level_shows_log(MorkDebugLevel level);

#endif
