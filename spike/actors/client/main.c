// The 300-actor client: the core composes a scripted crowd, the GPU skins it from a palette
// texture. `actors-client <mobs dir> [--frames TSV | --shots DIR] [--headless | --fallback] [--count N]
// [--warmup N] [--measure N]`
//   (no mode)   a window circling over the crowd until closed
//   --frames    time each stage over a fixed scripted run and write the TSV report
//   --shots     render the shot plan and write each as a PNG
//   --headless  with --frames or --shots, no window: draw offscreen at the window's size on a
//               hardware GPU through EGL; exit code 3 when the host has no hardware GPU, 1 when
//               it has one that gives no context
//   --fallback  with --frames or --shots, says that the window is Xvfb's, the software fallback
//               for a host with no hardware GPU
// Every mode first checks that the GPU can fetch RGBA32F texels in the vertex shader, and stops
// with exit code 2 when it cannot.
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include "crowd.h"
#include "director.h"
#include "gpu_counts.h"
#include "gpu_timer.h"
#include "probe.h"
#include "render.h"
#include "shot.h"
#include "sokol_gfx.h"
#include "sokol_log.h"
#include "sokol_time.h"
#include "stats.h"
#include "surface.h"

enum { WIDTH = 1280, HEIGHT = 720 };
enum { EXIT_NO_HARDWARE_GPU = 3 };
// The scenario advances by a fixed step each frame, so every run is the same whatever its speed.
static const float step = 1.0f / 60.0f;
// Far from the world's origin, so the camera-relative path is exercised, not assumed.
static const ActorsPosition crowd_origin = {{100000, 0, -50000}, {0, 0, 0}};

typedef enum Mode { MODE_WINDOW, MODE_FRAMES, MODE_SHOTS } Mode;

typedef struct Options {
    Mode mode;
    const char *mobs_dir;
    const char *target; // TSV path or shots directory
    bool headless; // drawn offscreen on a hardware GPU through EGL
    bool fallback; // in a window under Xvfb, since the host has no hardware GPU
    int count, warmup, measure;
} Options;

enum { GPU_UPLOAD, GPU_DRAW };
enum { M_SCRIPT, M_COMPOSE, M_UPLOAD_CPU, M_DRAW_CPU, M_UPLOAD_GPU, M_DRAW_GPU, M_FRAME, MEASURES };

static struct {
    Options options;
    Crowd crowd;
    Renderer renderer;
    GpuTimer gpu;
    GpuCounter counter;
    ProbeResult probe;
    char probe_line[512];
    Samples samples[MEASURES];
    Samples counts[GPU_COUNTS]; // per frame, when the driver counts
    long frame; // frames since the probe
    uint64_t last_frame_tick;
    int shot; // next shot of the plan
    uint32_t draws; // draw calls per frame, most seen
    int exit_code;
} app;

static void fail(int code) {
    app.exit_code = code;
    surface_quit();
}

static bool measuring(long frame) {
    return app.options.mode == MODE_FRAMES && frame >= app.options.warmup &&
           frame < app.options.warmup + app.options.measure;
}

static void init(void) {
    sg_setup(&(sg_desc){.environment = surface_environment(), .logger.func = slog_func});
    sg_enable_stats();
    stm_setup();
    if (!crowd_create(&app.crowd, app.options.mobs_dir, app.options.count, crowd_origin) ||
        !render_init(&app.renderer, app.crowd.core, CROWD_MOB_COUNT, app.options.count, CROWD_MAX_BONES)) {
        fail(1);
        return;
    }
    gpu_timer_init(&app.gpu);
    static const struct {
        const char *measure, *unit;
    } measures[MEASURES] = {
        [M_SCRIPT] = {"script inputs, all actors", "us"},
        [M_COMPOSE] = {"compose all actors (pump)", "us"},
        [M_UPLOAD_CPU] = {"palette upload, cpu", "us"},
        [M_DRAW_CPU] = {"draw submit, cpu", "us"},
        [M_UPLOAD_GPU] = {"palette upload, gpu", "us"},
        [M_DRAW_GPU] = {"draw, gpu", "us"},
        [M_FRAME] = {"frame interval", "us"},
    };
    for (int m = 0; m < MEASURES; m++) {
        if (!samples_init(&app.samples[m], measures[m].measure, measures[m].unit, app.options.measure)) fail(1);
    }
    gpu_counter_init(&app.counter);
    static char count_measures[GPU_COUNTS][64];
    for (int c = 0; c < GPU_COUNTS; c++) {
        snprintf(count_measures[c], sizeof count_measures[c], "crowd draw, %s", gpu_count_name((GpuCount)c));
        if (!samples_init(&app.counts[c], count_measures[c], "count", app.options.measure)) fail(1);
    }
}

// Where the frames were drawn, which decides what their GPU times measure.
static const char *render_path(void) {
    if (app.options.headless) return "offscreen on a hardware GPU through headless EGL";
    if (app.options.fallback) return "window under Xvfb, the software fallback for a host with no hardware GPU";
    return "window";
}

// The crowd's geometry, which every frame submits whole: each kind's mesh, and their sum over
// the actors.
static void write_geometry(FILE *file) {
    ActorsView view = crowd_view(&app.crowd);
    RenderLoad load = render_load(&app.renderer, &view);
    fprintf(file, "# per frame %llu vertices, %llu triangles:", (unsigned long long)load.vertices,
            (unsigned long long)load.triangles);
    for (uint32_t k = 0; k < view.kind_count; k++) {
        RenderLoad mesh = render_kind_mesh(&app.renderer, k);
        fprintf(file, "%s %u x %s of %llu vertices, %llu triangles", k ? ";" : "", view.kinds[k].rows,
                crowd_kind_name(k), (unsigned long long)mesh.vertices, (unsigned long long)mesh.triangles);
    }
    fprintf(file, "\n");
}

static bool write_report(void) {
    FILE *file = fopen(app.options.target, "w");
    if (!file) {
        fprintf(stderr, "frames: cannot write %s: %s\n", app.options.target, strerror(errno));
        return false;
    }
    char host[256] = "unknown";
    gethostname(host, sizeof host - 1);
    fprintf(file, "# %s\n", app.probe_line);
    fprintf(file, "# %d actors, %u draws per frame (ground and one per mob kind), %dx%d %s, %d warm-up frames\n",
            app.options.count, app.draws, surface_width(), surface_height(), render_path(), app.options.warmup);
    write_geometry(file);
    if (!app.counter.available) fprintf(file, "# no pipeline statistics: the driver lacks ARB_pipeline_statistics_query\n");
    stats_write_header(file);
    for (int m = 0; m < MEASURES; m++) {
        stats_write_row(file, host, &app.samples[m]);
        stats_write_row(stdout, host, &app.samples[m]);
    }
    for (int c = 0; c < GPU_COUNTS && app.counter.available; c++) {
        stats_write_row(file, host, &app.counts[c]);
        stats_write_row(stdout, host, &app.counts[c]);
    }
    fclose(file);
    printf("report: %s\n", app.options.target);
    return true;
}

static bool probe(void) {
    app.probe = probe_vertex_fetch();
    probe_describe(&app.probe, app.probe_line, sizeof app.probe_line);
    printf("%s\n", app.probe_line);
    fflush(stdout);
    if (probe_ok(&app.probe)) return true;
    fprintf(stderr, "this GPU cannot skin the crowd from an RGBA32F palette\n");
    return false;
}

// The camera of this moment of the run, and in the shot plan whether this frame is a shot.
static Camera direct(const Shot **shot) {
    *shot = NULL;
    if (app.options.mode != MODE_SHOTS) return director_camera(&app.crowd, VIEW_ORBIT, 0, app.crowd.time);
    const Shot *next = &director_shots[app.shot];
    // The pump about to happen ends at crowd.time + step.
    if (app.crowd.time + step >= next->at - step * 0.5) *shot = next;
    return director_camera(&app.crowd, next->view, next->bearing_degrees, app.crowd.time);
}

static void collect_gpu(void) {
    GpuTimes times = gpu_timer_frame(&app.gpu, app.frame);
    if (measuring(times.frame)) {
        double upload = times.microseconds[GPU_UPLOAD], draw = times.microseconds[GPU_DRAW];
        if (upload >= 0) samples_add(&app.samples[M_UPLOAD_GPU], upload);
        if (draw >= 0) samples_add(&app.samples[M_DRAW_GPU], draw);
    }
    GpuCountsOf counted = gpu_counter_frame(&app.counter, app.frame);
    if (measuring(counted.frame)) {
        for (int c = 0; c < GPU_COUNTS; c++) samples_add(&app.counts[c], (double)counted.counts[c]);
    }
}

static void frame(void) {
    if (app.exit_code) return;
    uint64_t frame_start = stm_now();
    if (app.frame == 0 && app.last_frame_tick == 0) {
        app.last_frame_tick = frame_start;
        bool ok = probe();
        sg_commit();
        if (!ok) fail(2);
        return;
    }
    double frame_us = stm_us(stm_diff(frame_start, app.last_frame_tick));
    app.last_frame_tick = frame_start;
    collect_gpu();

    const Shot *shot;
    Camera camera = direct(&shot);
    uint64_t t0 = stm_now();
    crowd_script(&app.crowd, step);
    uint64_t t1 = stm_now();
    if (!crowd_pump(&app.crowd, step, camera.eye)) {
        fail(1);
        return;
    }
    uint64_t t2 = stm_now();
    ActorsView view = crowd_view(&app.crowd);
    gpu_timer_begin(&app.gpu, GPU_UPLOAD);
    render_upload(&app.renderer, &view);
    gpu_timer_end(&app.gpu);
    uint64_t t3 = stm_now();
    sg_begin_pass(&(sg_pass){
        .action = {
            .colors[0] = {.load_action = SG_LOADACTION_CLEAR, .clear_value = {0.55f, 0.62f, 0.70f, 1.0f}},
            .depth = {.load_action = SG_LOADACTION_CLEAR, .clear_value = 1.0f},
        },
        .swapchain = surface_swapchain(),
    });
    gpu_timer_begin(&app.gpu, GPU_DRAW);
    float aspect = (float)surface_width() / (float)surface_height();
    render_draw_ground(&app.renderer, &camera, app.crowd.origin, aspect);
    gpu_counter_begin(&app.counter);
    render_draw_crowd(&app.renderer, &view, &camera, aspect);
    gpu_counter_end(&app.counter);
    gpu_timer_end(&app.gpu);
    sg_end_pass();
    uint64_t t4 = stm_now();

    if (measuring(app.frame)) {
        samples_add(&app.samples[M_SCRIPT], stm_us(stm_diff(t1, t0)));
        samples_add(&app.samples[M_COMPOSE], stm_us(stm_diff(t2, t1)));
        samples_add(&app.samples[M_UPLOAD_CPU], stm_us(stm_diff(t3, t2)));
        samples_add(&app.samples[M_DRAW_CPU], stm_us(stm_diff(t4, t3)));
        if (app.frame > app.options.warmup) samples_add(&app.samples[M_FRAME], frame_us);
    }
    if (shot) {
        char path[4096];
        snprintf(path, sizeof path, "%s/%s.png", app.options.target, shot->name);
        if (!shot_save(path, surface_width(), surface_height())) {
            fprintf(stderr, "shots: cannot write %s\n", path);
            fail(1);
        }
        printf("shot: %s\n", path);
        app.shot++;
    }
    sg_commit();
    uint32_t draws = sg_query_stats().prev_frame.num_draw;
    if (draws > app.draws) app.draws = draws;
    app.frame++;

    if (app.options.mode == MODE_SHOTS && app.shot == director_shot_count) surface_quit();
    // The last measured frame's GPU times arrive a ring later.
    if (app.options.mode == MODE_FRAMES && app.frame == app.options.warmup + app.options.measure + GPU_TIMER_RING) {
        if (!write_report()) app.exit_code = 1;
        surface_quit();
    }
}

static void cleanup(void) {
    if (sg_isvalid()) {
        gpu_timer_shutdown(&app.gpu);
        gpu_counter_shutdown(&app.counter);
        render_shutdown(&app.renderer);
        sg_shutdown();
    }
    crowd_destroy(&app.crowd);
    for (int m = 0; m < MEASURES; m++) samples_free(&app.samples[m]);
    for (int c = 0; c < GPU_COUNTS; c++) samples_free(&app.counts[c]);
}

static bool parse(int argc, char **argv, Options *options) {
    *options = (Options){.count = 300, .warmup = 120, .measure = 1200};
    if (argc < 2) return false;
    options->mobs_dir = argv[1];
    for (int i = 2; i < argc; i++) {
        const char *flag = argv[i];
        if (!strcmp(flag, "--headless")) {
            options->headless = true;
            continue;
        }
        if (!strcmp(flag, "--fallback")) {
            options->fallback = true;
            continue;
        }
        if (i + 1 >= argc) return false;
        const char *value = argv[++i];
        if (!strcmp(flag, "--frames")) {
            options->mode = MODE_FRAMES;
            options->target = value;
        } else if (!strcmp(flag, "--shots")) {
            options->mode = MODE_SHOTS;
            options->target = value;
        } else if (!strcmp(flag, "--count")) {
            options->count = atoi(value);
        } else if (!strcmp(flag, "--warmup")) {
            options->warmup = atoi(value);
        } else if (!strcmp(flag, "--measure")) {
            options->measure = atoi(value);
        } else {
            return false;
        }
    }
    bool batch = options->mode != MODE_WINDOW;
    return options->count > 0 && options->warmup >= 0 && options->measure > 0 &&
           (batch || !(options->headless || options->fallback)) && !(options->headless && options->fallback);
}

int main(int argc, char **argv) {
    if (!parse(argc, argv, &app.options)) {
        fprintf(stderr, "usage: actors-client <mobs dir> [--frames TSV | --shots DIR] [--headless | --fallback] "
                        "[--count N] [--warmup N] [--measure N]\n");
        return 2;
    }
    if (app.options.mode == MODE_SHOTS && mkdir(app.options.target, 0777) != 0 && errno != EEXIST) {
        fprintf(stderr, "shots: cannot make %s: %s\n", app.options.target, strerror(errno));
        return 1;
    }
    const SurfaceDesc surface = {
        .width = WIDTH,
        .height = HEIGHT,
        .title = "mork actors spike",
        // Frame timings measure the work, not the display's refresh.
        .vsync = app.options.mode == MODE_WINDOW,
        .init = init,
        .frame = frame,
        .cleanup = cleanup,
    };
    if (!app.options.headless) {
        surface_run_window(&surface);
        return app.exit_code;
    }
    switch (surface_run_headless(&surface)) {
    case SURFACE_RAN:
        return app.exit_code;
    case SURFACE_NO_GPU:
        return EXIT_NO_HARDWARE_GPU;
    case SURFACE_GPU_FAILED:
        return 1;
    }
    return 1;
}
