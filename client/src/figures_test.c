/* What the debug text's figures say of a made-up window, in both shapes, before the window holds a
   frame, and the levels the debug text's key steps through (unit_test.h). */

#include <string.h>

#include "figures.h"
#include "test_check.h"
#include "unit_test.h"

/* A second of sixty frames, as the owner's mockups had it. */
static FigureWindow made_up_window(void)
{
    FigureWindow window = { .window_ms = 1000 };
    const struct {
        Figure figure;
        uint64_t mean_us;
        uint64_t worst_us;
        uint32_t counted;
        uint64_t durations;
    } figures[] = {
        { FIGURE_INTERVAL, 16667, 18910, 60, 60 }, { FIGURE_CPU, 3620, 5200, 60, 60 },
        { FIGURE_PUMP, 410, 800, 60, 60 },         { FIGURE_ACTORS_PUMP, 100, 200, 60, 60 },
        { FIGURE_VISIT, 50, 90, 60, 60 },          { FIGURE_ACTORS_SCRIPT, 120, 300, 60, 60 },
        { FIGURE_UPLOAD, 300, 1800, 60, 60 },      { FIGURE_DRAW, 1200, 1500, 60, 60 },
        { FIGURE_UI, 200, 400, 60, 60 },           { FIGURE_UI_SCRIPT, 410, 580, 60, 60 },
        { FIGURE_GPU, 6900, 8100, 58, 58 },        { FIGURE_GPU_TERRAIN, 4000, 5600, 58, 58 },
        { FIGURE_GPU_ACTORS, 1000, 1200, 58, 58 }, { FIGURE_GPU_UPLOAD, 500, 900, 58, 58 },
        { FIGURE_MESH, 1210, 3900, 5, 7 },         { FIGURE_LIGHT, 300, 620, 2, 2 },
    };
    for (Figure figure = 0; figure < FIGURES; figure++) {
        window.timings[figure] = (MorkRecent){ .frames = 60, .span_us = 1000000 };
    }
    for (size_t i = 0; i < sizeof figures / sizeof figures[0]; i++) {
        MorkRecent *recent = &window.timings[figures[i].figure];
        recent->mean_us = figures[i].mean_us;
        recent->worst_us = figures[i].worst_us;
        recent->counted = figures[i].counted;
        recent->durations = figures[i].durations;
    }
    window.heap = (MorkRecentHeap){
        .frames = 60,
        .allocations_mean = 12,
        .allocations_worst = 41,
        .bytes_mean = 3174,
        .bytes_worst = 9000,
        .live_bytes = 43201331,
        .resident_bytes = 642151629,
        .resident_change = 0,
    };
    return window;
}

/* Fails unless line `at` of `lines` is `expected`. */
static void check_line(const char *shape, const FigureLines *lines, int at, const char *expected)
{
    const char *line = at < lines->count ? lines->line[at] : "(none)";
    check(strcmp(line, expected) == 0, "%s line %d: `%s`, not `%s`", shape, at, line, expected);
}

static void compact_checks(void)
{
    FigureWindow window = made_up_window();
    FigureLines lines;
    figures_compact(&window, &lines);
    check(lines.count == 2, "the compact figures are two lines, not %d", lines.count);
    check_line("compact", &lines, 0,
               "60.0 fps  16.7/18.9 ms | cpu 3.6/5.2 | gpu 6.9/8.1 | heap 12/41 a frame, 3.1 KiB | 612 MiB +0.0");
    check_line("compact", &lines, 1, "worst of 1.0 s:  gpu terrain 5.6  mesh jobs 3.9  upload 1.8  draw 1.5");
}

static void table_checks(void)
{
    FigureWindow window = made_up_window();
    FigureLines lines;
    figures_table(&window, &lines);
    check(lines.count == 20, "the table is 20 lines, not %d", lines.count);
    check_line("table", &lines, 0, "last 1.0 s          mean   worst   60 frames, 60.0 fps");
    check_line("table", &lines, 1, "frame interval     16.67   18.91 ms wall");
    check_line("table", &lines, 2, "cpu frame           3.62    5.20 ms main thread");
    check_line("table", &lines, 3, "  pump              0.41    0.80");
    check_line("table", &lines, 11, "gpu frame           6.90    8.10 ms, 58 of 60 frames timed");
    check_line("table", &lines, 12, "  terrain           4.00    5.60");
    check_line("table", &lines, 15, "mesh jobs           1.21    3.90 ms, 7 jobs in 5 frames");
    check_line("table", &lines, 16, "column jobs         0.00    0.00 ms, 0 jobs in 0 frames");
    check_line("table", &lines, 18, "heap                  12      41 allocations a frame, 3.1 KiB asked; live 41.2 MiB");
    check_line("table", &lines, 19, "resident         612.4 MiB, +0.0 over the window");
}

static void empty_checks(void)
{
    FigureWindow window = { .window_ms = 1500 };
    FigureLines lines;
    figures_compact(&window, &lines);
    check(lines.count == 1, "a window of no frame is one compact line, not %d", lines.count);
    check_line("empty compact", &lines, 0, "figures: no whole frame in the last 1.5 s yet");
    figures_table(&window, &lines);
    check(lines.count == 1, "a window of no frame is one table line, not %d", lines.count);
    check_line("empty table", &lines, 0, "figures: no whole frame in the last 1.5 s yet");
}

static void level_checks(void)
{
    const MorkDebugLevel round[] = { MorkDebugLevel_StateAndFigures, MorkDebugLevel_StateAndTable,
                                     MorkDebugLevel_Figures, MorkDebugLevel_Hidden };
    constexpr size_t steps = sizeof round / sizeof round[0];
    for (size_t i = 0; i < steps; i++) {
        MorkDebugLevel next = debug_level_next(round[i]);
        check(next == round[(i + 1) % steps], "level %u steps to %u, not %u", (unsigned)round[i], (unsigned)next,
              (unsigned)round[(i + 1) % steps]);
    }
    check(debug_level_next(MorkDebugLevel_State) == MorkDebugLevel_StateAndFigures,
          "a scripted run's state lines step to play's first level");
    check(debug_level_shows_state(MorkDebugLevel_State) && !debug_level_shows_compact(MorkDebugLevel_State)
              && !debug_level_shows_table(MorkDebugLevel_State),
          "a scripted run's level shows the state lines alone");
    check(debug_level_shows_state(MorkDebugLevel_StateAndFigures)
              && debug_level_shows_compact(MorkDebugLevel_StateAndFigures),
          "play's level shows the state lines, the in-game time among them, and the compact figures");
    check(debug_level_shows_state(MorkDebugLevel_StateAndTable) && debug_level_shows_table(MorkDebugLevel_StateAndTable)
              && !debug_level_shows_compact(MorkDebugLevel_StateAndTable),
          "the closer look shows the state lines and the table");
    check(!debug_level_shows_state(MorkDebugLevel_Figures) && debug_level_shows_compact(MorkDebugLevel_Figures),
          "the figures alone are the compact lines");
    check(!debug_level_shows_state(MorkDebugLevel_Hidden) && !debug_level_shows_compact(MorkDebugLevel_Hidden)
              && !debug_level_shows_table(MorkDebugLevel_Hidden),
          "hidden shows neither");
}

void figures_checks(void)
{
    compact_checks();
    table_checks();
    empty_checks();
    level_checks();
}
