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
/* The most lines a shape has: the table's. */
constexpr int FIGURE_LINES = 24;

/* The lines of one shape, made at the text's cadence and drawn each frame until the next. */
typedef struct {
    int count;
    char line[FIGURE_LINES][FIGURE_LINE_BYTES];
} FigureLines;

/* The two compact lines: the frame rate, the frame's interval, CPU and GPU, the heap a frame and
   the resident bytes; then the window's four worst systems by their worst frame. */
void figures_compact(const FigureWindow *window, FigureLines *out);
/* The table: a row a timing with its mean and worst a frame, the systems under their frame's CPU
   or GPU, the jobs with their count, then the heap and the resident bytes. */
void figures_table(const FigureWindow *window, FigureLines *out);

/* The level the key steps `level` to: the state lines with the compact lines, with the table, the
   compact lines alone, nothing, and round again. A scripted run's state lines alone step to play's
   first. */
MorkDebugLevel debug_level_next(MorkDebugLevel level);
/* Whether `level` shows the state lines, and which of the figures' shapes, if any. */
bool debug_level_shows_state(MorkDebugLevel level);
bool debug_level_shows_compact(MorkDebugLevel level);
bool debug_level_shows_table(MorkDebugLevel level);

#endif
