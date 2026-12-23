#include "figures.h"

#include <inttypes.h>
#include <stdarg.h>
#include <stdio.h>
#include <string.h>

#include "platform.h"

const uint32_t figures_timings[FIGURES] = {
    [FIGURE_INTERVAL] = MorkTiming_FrameInterval,
    [FIGURE_CPU] = MorkTiming_Frame,
    [FIGURE_PUMP] = MorkTiming_Pump,
    [FIGURE_ACTORS_PUMP] = MorkTiming_ActorsPump,
    [FIGURE_VISIT] = MorkTiming_Visit,
    [FIGURE_ACTORS_SCRIPT] = MorkTiming_ActorsScript,
    [FIGURE_UPLOAD] = MorkTiming_TerrainUpload,
    [FIGURE_ACTORS_UPLOAD] = MorkTiming_ActorsUpload,
    [FIGURE_DRAW] = MorkTiming_Draw,
    [FIGURE_UI] = MorkTiming_Ui,
    [FIGURE_UI_SCRIPT] = MorkTiming_UiScript,
    [FIGURE_GPU] = MorkTiming_Gpu,
    [FIGURE_GPU_TERRAIN] = MorkTiming_GpuTerrain,
    [FIGURE_GPU_ACTORS] = MorkTiming_GpuActors,
    [FIGURE_GPU_UPLOAD] = MorkTiming_GpuUpload,
    [FIGURE_MESH] = MorkTiming_MeshJob,
    [FIGURE_COLUMN] = MorkTiming_ColumnJob,
    [FIGURE_LIGHT] = MorkTiming_LightJob,
};

/* Each figure's name in the table, its row indented under the frame's CPU or GPU it is part of, and
   among the window's worst, where the frame's own figures, which hold the others, are not. */
typedef struct {
    const char *row;
    const char *worst;
} FigureName;

static const FigureName names[FIGURES] = {
    [FIGURE_INTERVAL] = { "frame interval", nullptr },
    [FIGURE_CPU] = { "cpu frame", nullptr },
    [FIGURE_PUMP] = { "  pump", "pump" },
    [FIGURE_ACTORS_PUMP] = { "  actors pump", "actors pump" },
    [FIGURE_VISIT] = { "  visit", "visit" },
    [FIGURE_ACTORS_SCRIPT] = { "  actors script", "actors script" },
    [FIGURE_UPLOAD] = { "  upload", "upload" },
    [FIGURE_ACTORS_UPLOAD] = { "  actors upload", "actors upload" },
    [FIGURE_DRAW] = { "  draw", "draw" },
    [FIGURE_UI] = { "  ui", "ui" },
    [FIGURE_UI_SCRIPT] = { "  ui script", "ui script" },
    [FIGURE_GPU] = { "gpu frame", nullptr },
    [FIGURE_GPU_TERRAIN] = { "  terrain", "gpu terrain" },
    [FIGURE_GPU_ACTORS] = { "  actors", "gpu actors" },
    [FIGURE_GPU_UPLOAD] = { "  upload", "gpu upload" },
    [FIGURE_MESH] = { "mesh jobs", "mesh jobs" },
    [FIGURE_COLUMN] = { "column jobs", "column jobs" },
    [FIGURE_LIGHT] = { "light jobs", "light jobs" },
};

/* The figures among the window's worst the compact lines name. */
constexpr int WORST_NAMED = 4;
constexpr double KIB = 1024.0;
constexpr double MIB = 1024.0 * 1024.0;
constexpr double GIB = 1024.0 * 1024.0 * 1024.0;

static double ms(uint64_t micros)
{
    return (double)micros / 1000.0;
}

static double seconds(uint32_t millis)
{
    return (double)millis / 1000.0;
}

/* No lines yet. */
static void clear(FigureLines *out)
{
    out->count = 0;
    out->full = false;
}

/* A new line of `out`, formatted as printf does; past FIGURE_LINES the line is left out. */
[[gnu::format(printf, 2, 3)]] static void add(FigureLines *out, const char *format, ...)
{
    if (out->count == FIGURE_LINES) {
        out->full = true;
        return;
    }
    va_list args;
    va_start(args, format);
    vsnprintf(out->line[out->count++], FIGURE_LINE_BYTES, format, args);
    va_end(args);
}

/* More of the line added last, formatted as printf does, cut at its end; nothing when that line was
   left out. */
[[gnu::format(printf, 2, 3)]] static void append(FigureLines *out, const char *format, ...)
{
    if (out->full || out->count == 0) {
        return;
    }
    char *line = out->line[out->count - 1];
    size_t used = strlen(line);
    va_list args;
    va_start(args, format);
    vsnprintf(line + used, FIGURE_LINE_BYTES - used, format, args);
    va_end(args);
}

/* `bytes` in the largest unit that leaves at least one of it. */
static void bytes_text(double bytes, char *out, size_t capacity)
{
    double size = bytes < 0 ? -bytes : bytes;
    if (size < KIB) {
        snprintf(out, capacity, "%.0f B", bytes);
    } else if (size < MIB) {
        snprintf(out, capacity, "%.1f KiB", bytes / KIB);
    } else if (size < GIB) {
        snprintf(out, capacity, "%.1f MiB", bytes / MIB);
    } else {
        snprintf(out, capacity, "%.2f GiB", bytes / GIB);
    }
}

static double fps(const FigureWindow *window)
{
    const MorkRecent *interval = &window->timings[FIGURE_INTERVAL];
    return interval->span_us > 0 ? (double)interval->frames * 1e6 / (double)interval->span_us : 0.0;
}

/* The one line that stands for either shape before the window holds a whole frame. */
static bool no_frames(const FigureWindow *window, FigureLines *out)
{
    clear(out);
    if (window->timings[FIGURE_INTERVAL].frames > 0) {
        return false;
    }
    add(out, "figures: no whole frame in the last %.1f s yet", seconds(window->window_ms));
    return true;
}

void figures_compact(const FigureWindow *window, FigureLines *out)
{
    if (no_frames(window, out)) {
        return;
    }
    const MorkRecent *t = window->timings;
    const MorkRecentHeap *heap = &window->heap;
    char asked[32];
    char asked_worst[32];
    bytes_text((double)heap->bytes_mean, asked, sizeof asked);
    bytes_text((double)heap->bytes_worst, asked_worst, sizeof asked_worst);
    add(out,
        "%.1f fps  %.1f/%.1f ms | cpu %.1f/%.1f | gpu %.1f/%.1f | heap %" PRIu64 "/%" PRIu64
        " a frame, %s/%s | %.0f MiB %+.1f",
        fps(window), ms(t[FIGURE_INTERVAL].mean_us), ms(t[FIGURE_INTERVAL].worst_us), ms(t[FIGURE_CPU].mean_us),
        ms(t[FIGURE_CPU].worst_us), ms(t[FIGURE_GPU].mean_us), ms(t[FIGURE_GPU].worst_us), heap->allocations_mean,
        heap->allocations_worst, asked, asked_worst, (double)heap->resident_bytes / MIB,
        (double)heap->resident_change / MIB);
    /* The worst a frame of each system, largest first, the earlier figure first among equals. The
       systems named hold no other's time: each CPU figure is its own scope on the main thread, or
       another thread's (the actors' pump is the core's, after the actors' script; the UI's script
       runs on its own thread, beside the UI's handing on the main thread), and each GPU figure is
       its own span. The frame's own figures, which hold them all, are not named. */
    bool named[FIGURES] = {};
    add(out, "worst of %.1f s:", seconds(window->window_ms));
    for (int place = 0; place < WORST_NAMED; place++) {
        int worst = -1;
        for (int figure = 0; figure < FIGURES; figure++) {
            bool candidate = names[figure].worst != nullptr && !named[figure] && t[figure].worst_us > 0;
            if (candidate && (worst < 0 || t[figure].worst_us > t[worst].worst_us)) {
                worst = figure;
            }
        }
        if (worst < 0) {
            break;
        }
        named[worst] = true;
        append(out, "  %s %.1f", names[worst].worst, ms(t[worst].worst_us));
    }
}

/* A row of the table: the figure's name, its mean and worst a frame in ms, and what follows. */
static void row(FigureLines *out, const FigureWindow *window, Figure figure)
{
    const MorkRecent *recent = &window->timings[figure];
    add(out, "%-16s %7.2f %7.2f", names[figure].row, ms(recent->mean_us), ms(recent->worst_us));
}

void figures_table(const FigureWindow *window, FigureLines *out)
{
    if (no_frames(window, out)) {
        return;
    }
    const MorkRecent *t = window->timings;
    char last[32];
    snprintf(last, sizeof last, "last %.1f s", seconds(window->window_ms));
    add(out, "%-16s %7s %7s   %" PRIu32 " frames, %.1f fps", last, "mean", "worst", t[FIGURE_INTERVAL].frames,
        fps(window));
    row(out, window, FIGURE_INTERVAL);
    append(out, " ms wall");
    row(out, window, FIGURE_CPU);
    append(out, " ms main thread");
    for (Figure figure = FIGURE_PUMP; figure <= FIGURE_UI_SCRIPT; figure++) {
        row(out, window, figure);
    }
    row(out, window, FIGURE_GPU);
    append(out, " ms, %" PRIu32 " of %" PRIu32 " frames timed", t[FIGURE_GPU].counted, t[FIGURE_GPU].frames);
    for (Figure figure = FIGURE_GPU_TERRAIN; figure <= FIGURE_GPU_UPLOAD; figure++) {
        row(out, window, figure);
    }
    for (Figure figure = FIGURE_MESH; figure <= FIGURE_LIGHT; figure++) {
        row(out, window, figure);
        append(out, " ms, %" PRIu64 " jobs in %" PRIu32 " frames", t[figure].durations, t[figure].counted);
    }
    const MorkRecentHeap *heap = &window->heap;
    char asked[32];
    char asked_worst[32];
    char live[32];
    bytes_text((double)heap->bytes_mean, asked, sizeof asked);
    bytes_text((double)heap->bytes_worst, asked_worst, sizeof asked_worst);
    bytes_text((double)heap->live_bytes, live, sizeof live);
    add(out, "%-16s %7" PRIu64 " %7" PRIu64 " allocations a frame, %s asked, %s at worst; live %s", "heap",
        heap->allocations_mean, heap->allocations_worst, asked, asked_worst, live);
    add(out, "%-16s %.1f MiB, %+.1f over the window", "resident", (double)heap->resident_bytes / MIB,
        (double)heap->resident_change / MIB);
}

bool figures_due(uint64_t now_ns, uint64_t made_ns, uint32_t redraw_ms, bool forced)
{
    return forced || made_ns == 0 || now_ns - made_ns >= (uint64_t)redraw_ms * NANOS_PER_MILLI;
}

MorkDebugLevel debug_level_next(const MorkDebugText *text, MorkDebugLevel level)
{
    for (uint32_t at = 0; at < text->cycle_length; at++) {
        if (text->cycle[at] == level) {
            return text->cycle[(at + 1) % text->cycle_length];
        }
    }
    return text->cycle[0];
}

bool debug_level_shows_state(MorkDebugLevel level)
{
    return level == MorkDebugLevel_State || level == MorkDebugLevel_StateAndFigures
        || level == MorkDebugLevel_StateAndTable;
}

bool debug_level_shows_compact(MorkDebugLevel level)
{
    return level == MorkDebugLevel_StateAndFigures || level == MorkDebugLevel_Figures;
}

bool debug_level_shows_table(MorkDebugLevel level)
{
    return level == MorkDebugLevel_StateAndTable || level == MorkDebugLevel_Table;
}

bool debug_level_shows_log(MorkDebugLevel level)
{
    return debug_level_shows_state(level) && !debug_level_shows_table(level);
}
