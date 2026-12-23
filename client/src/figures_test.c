/* What the debug text's figures say of a made-up window, in both shapes, before the window holds a
   frame, and the levels the debug text's key steps through (unit_test.h). */

#include <string.h>

#include "figures.h"
#include "test_check.h"
#include "unit_test.h"

/* A second of sixty frames at a 60 Hz refresh, every shape's figures in it. */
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
        { FIGURE_UPLOAD, 300, 1800, 60, 60 },      { FIGURE_ACTORS_UPLOAD, 700, 900, 60, 60 },
        { FIGURE_DRAW, 1200, 1500, 60, 60 },       { FIGURE_UI, 200, 400, 60, 60 },
        { FIGURE_UI_SCRIPT, 410, 580, 60, 60 },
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
               "60.0 fps  16.7/18.9 ms | cpu 3.6/5.2 | gpu 6.9/8.1 | heap 12/41 a frame, 3.1 KiB/8.8 KiB | 612 MiB "
               "+0.0");
    check_line("compact", &lines, 1, "worst of 1.0 s:  gpu terrain 5.6  mesh jobs 3.9  upload 1.8  draw 1.5");

    /* Bytes in each unit, and the resident bytes falling. */
    window.heap.bytes_mean = 512;
    window.heap.bytes_worst = 3ull * 1024 * 1024 * 1024;
    window.heap.resident_change = -3 * 1024 * 1024 / 2;
    figures_compact(&window, &lines);
    check_line("compact", &lines, 0,
               "60.0 fps  16.7/18.9 ms | cpu 3.6/5.2 | gpu 6.9/8.1 | heap 12/41 a frame, 512 B/3.00 GiB | 612 MiB "
               "-1.5");
    window.heap.live_bytes = -2048;
    figures_table(&window, &lines);
    check_line("table", &lines, 19,
               "heap                  12      41 allocations a frame, 512 B asked, 3.00 GiB at worst; live -2.0 KiB");
    check_line("table", &lines, 20, "resident         612.4 MiB, -1.5 over the window");
}

static void table_checks(void)
{
    FigureWindow window = made_up_window();
    FigureLines lines;
    figures_table(&window, &lines);
    check(lines.count == FIGURE_LINES && !lines.full, "the table fills its %d lines, not %d%s", FIGURE_LINES,
          lines.count, lines.full ? " and more" : "");
    check_line("table", &lines, 0, "last 1.0 s          mean   worst   60 frames, 60.0 fps");
    check_line("table", &lines, 1, "frame interval     16.67   18.91 ms wall");
    check_line("table", &lines, 2, "cpu frame           3.62    5.20 ms main thread");
    check_line("table", &lines, 3, "  pump              0.41    0.80");
    check_line("table", &lines, 8, "  actors upload     0.70    0.90");
    check_line("table", &lines, 12, "gpu frame           6.90    8.10 ms, 58 of 60 frames timed");
    check_line("table", &lines, 13, "  terrain           4.00    5.60");
    check_line("table", &lines, 16, "mesh jobs           1.21    3.90 ms, 7 jobs in 5 frames");
    check_line("table", &lines, 17, "column jobs         0.00    0.00 ms, 0 jobs in 0 frames");
    check_line("table", &lines, 19,
               "heap                  12      41 allocations a frame, 3.1 KiB asked, 8.8 KiB at worst; live 41.2 MiB");
    check_line("table", &lines, 20, "resident         612.4 MiB, +0.0 over the window");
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

/* Fails unless `text` steps from each of its cycle's levels to the next, round again. */
static void cycle_checks(const MorkDebugText *text)
{
    for (uint32_t at = 0; at < text->cycle_length; at++) {
        MorkDebugLevel next = debug_level_next(text, text->cycle[at]);
        MorkDebugLevel expected = text->cycle[(at + 1) % text->cycle_length];
        check(next == expected, "level %u steps to %u, not %u", (unsigned)text->cycle[at], (unsigned)next,
              (unsigned)expected);
    }
}

static void level_checks(void)
{
    const MorkDebugText three = {
        .cycle = { MorkDebugLevel_StateAndFigures, MorkDebugLevel_Table, MorkDebugLevel_Hidden },
        .cycle_length = 3,
    };
    cycle_checks(&three);
    const MorkDebugText four = {
        .cycle = { MorkDebugLevel_StateAndFigures, MorkDebugLevel_StateAndTable, MorkDebugLevel_Figures,
                   MorkDebugLevel_Hidden },
        .cycle_length = 4,
    };
    cycle_checks(&four);
    check(debug_level_next(&four, MorkDebugLevel_State) == MorkDebugLevel_StateAndFigures,
          "a scripted run's state lines, outside the cycle, step to its first level");
    const MorkDebugText one = { .cycle = { MorkDebugLevel_Hidden }, .cycle_length = 1 };
    check(debug_level_next(&one, MorkDebugLevel_Hidden) == MorkDebugLevel_Hidden, "a cycle of one stays");

    check(debug_level_shows_state(MorkDebugLevel_State) && !debug_level_shows_compact(MorkDebugLevel_State)
              && !debug_level_shows_table(MorkDebugLevel_State) && debug_level_shows_log(MorkDebugLevel_State),
          "a scripted run's level shows the state lines and the log alone");
    check(debug_level_shows_state(MorkDebugLevel_StateAndFigures)
              && debug_level_shows_compact(MorkDebugLevel_StateAndFigures)
              && debug_level_shows_log(MorkDebugLevel_StateAndFigures),
          "play's level shows the state lines, the in-game time among them, the compact figures and the log");
    check(debug_level_shows_state(MorkDebugLevel_StateAndTable) && debug_level_shows_table(MorkDebugLevel_StateAndTable)
              && !debug_level_shows_compact(MorkDebugLevel_StateAndTable)
              && !debug_level_shows_log(MorkDebugLevel_StateAndTable),
          "the state lines beside the table, the log giving way to it");
    check(!debug_level_shows_state(MorkDebugLevel_Table) && debug_level_shows_table(MorkDebugLevel_Table)
              && !debug_level_shows_log(MorkDebugLevel_Table),
          "the table alone");
    check(!debug_level_shows_state(MorkDebugLevel_Figures) && debug_level_shows_compact(MorkDebugLevel_Figures),
          "the compact lines alone");
    check(!debug_level_shows_state(MorkDebugLevel_Hidden) && !debug_level_shows_compact(MorkDebugLevel_Hidden)
              && !debug_level_shows_table(MorkDebugLevel_Hidden) && !debug_level_shows_log(MorkDebugLevel_Hidden),
          "hidden shows none");
}

/* The figures are made at the cadence: not every frame, and not never. */
static void due_checks(void)
{
    constexpr uint64_t made = 5000000000;
    constexpr uint32_t redraw_ms = 250;
    constexpr uint64_t every = 250000000;
    check(figures_due(made, 0, redraw_ms, false), "figures never made are due");
    check(!figures_due(made, made, redraw_ms, false), "not again in the frame they were made in");
    check(!figures_due(made + 16666667, made, redraw_ms, false), "not again the next frame");
    check(!figures_due(made + every - 1, made, redraw_ms, false), "not before the cadence comes round");
    check(figures_due(made + every, made, redraw_ms, false), "once it comes round");
    check(figures_due(made + 60 * every, made, redraw_ms, false), "and long after");
    check(figures_due(made + 1, made, redraw_ms, true), "at once when asked for, as a level just changed");
}

void figures_checks(void)
{
    compact_checks();
    table_checks();
    empty_checks();
    level_checks();
    due_checks();
}
