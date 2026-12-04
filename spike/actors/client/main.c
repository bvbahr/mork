// The 300-actor client: the core composes a scripted crowd, the GPU skins it from a palette
// texture. `actors-client <mobs dir> [--frames TSV | --shots DIR] [--headless] [--count N] [--warmup N] [--measure N]`
//   (no mode)   a window circling over the crowd until closed
//   --frames    time each stage over a fixed scripted run and write the TSV report
//   --shots     render the shot plan and write each as a PNG
//   --headless  with --frames or --shots, no window: draw offscreen at the window's size on a
//               hardware GPU through EGL; exit code 3 when the host has none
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
#include "gl_direct.h"
#include "gpu_timer.h"
#include "headless.h"
#include "probe.h"
#include "render.h"
#include "shot.h"
#include "sokol_app.h"
#include "sokol_gfx.h"
#include "sokol_glue.h"
#include "sokol_log.h"
#include "sokol_time.h"
#include "stats.h"

enum { WIDTH = 1280, HEIGHT = 720 };
enum { EXIT_NO_HEADLESS_GPU = 3 };
// The scenario advances by a fixed step each frame, so every run is the same whatever its speed.
static const float step = 1.0f / 60.0f;
// Far from the world's origin, so the camera-relative path is exercised, not assumed.
static const ActorsPosition crowd_origin = {{100000, 0, -50000}, {0, 0, 0}};

typedef enum Mode { MODE_WINDOW, MODE_FRAMES, MODE_SHOTS } Mode;

typedef struct Options {
    Mode mode;
    const char *mobs_dir;
    const char *target; // TSV path or shots directory
    bool headless;
    int count, warmup, measure;
} Options;

// Where a headless run draws its frames, in place of the window's swapchain.
typedef struct Offscreen {
    sg_image color, depth;
    sg_view color_view, depth_view;
} Offscreen;

enum { GPU_UPLOAD, GPU_DRAW };
enum { M_SCRIPT, M_COMPOSE, M_UPLOAD_CPU, M_DRAW_CPU, M_UPLOAD_GPU, M_DRAW_GPU, M_FRAME, MEASURES };

static struct {
    Options options;
    Offscreen offscreen;
    bool quitting; // headless: the run loop stops after this frame
    Crowd crowd;
    Renderer renderer;
    GpuTimer gpu;
    ProbeResult probe;
    char probe_line[512];
    Samples samples[MEASURES];
    long frame; // frames since the probe
    uint64_t last_frame_tick;
    int shot; // next shot of the plan
    uint32_t draws; // draw calls per frame, most seen
    int exit_code;
} app;

// The seam between the frame and what hosts it: a sokol_app window, or the headless run loop.

static void quit(void) {
    if (app.options.headless) {
        app.quitting = true;
    } else {
        sapp_quit();
    }
}

static int target_width(void) {
    return app.options.headless ? WIDTH : sapp_width();
}

static int target_height(void) {
    return app.options.headless ? HEIGHT : sapp_height();
}

static sg_environment environment(void) {
    if (!app.options.headless) return sglue_environment();
    return (sg_environment){.defaults = {
        .color_format = SG_PIXELFORMAT_RGBA8, .depth_format = SG_PIXELFORMAT_DEPTH_STENCIL, .sample_count = 1,
    }};
}

// A pass that draws to the frame's destination; the caller adds the action.
static sg_pass target_pass(void) {
    if (!app.options.headless) return (sg_pass){.swapchain = sglue_swapchain()};
    return (sg_pass){.attachments = {
        .colors[0] = app.offscreen.color_view, .depth_stencil = app.offscreen.depth_view,
    }};
}

// Formats as the environment's defaults, so the pipelines made for them draw here too.
static void offscreen_init(Offscreen *offscreen) {
    offscreen->color = sg_make_image(&(sg_image_desc){
        .usage.color_attachment = true,
        .width = WIDTH,
        .height = HEIGHT,
        .pixel_format = SG_PIXELFORMAT_RGBA8,
        .label = "offscreen color",
    });
    offscreen->depth = sg_make_image(&(sg_image_desc){
        .usage.depth_stencil_attachment = true,
        .width = WIDTH,
        .height = HEIGHT,
        .pixel_format = SG_PIXELFORMAT_DEPTH_STENCIL,
        .label = "offscreen depth",
    });
    offscreen->color_view = sg_make_view(&(sg_view_desc){.color_attachment.image = offscreen->color});
    offscreen->depth_view = sg_make_view(&(sg_view_desc){.depth_stencil_attachment.image = offscreen->depth});
}

static void fail(int code) {
    app.exit_code = code;
    quit();
}

static bool measuring(long frame) {
    return app.options.mode == MODE_FRAMES && frame >= app.options.warmup &&
           frame < app.options.warmup + app.options.measure;
}

static void init(void) {
    sg_setup(&(sg_desc){.environment = environment(), .logger.func = slog_func});
    sg_enable_stats();
    stm_setup();
    if (app.options.headless) offscreen_init(&app.offscreen);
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
            app.options.count, app.draws, target_width(), target_height(),
            app.options.headless ? "offscreen (headless EGL)" : "window", app.options.warmup);
    stats_write_header(file);
    for (int m = 0; m < MEASURES; m++) {
        stats_write_row(file, host, &app.samples[m]);
        stats_write_row(stdout, host, &app.samples[m]);
    }
    fclose(file);
    printf("report: %s\n", app.options.target);
    return true;
}

static bool probe(void) {
    app.probe = probe_vertex_fetch(target_pass(), target_width(), target_height());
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
    if (!measuring(times.frame)) return;
    if (times.microseconds[GPU_UPLOAD] >= 0) samples_add(&app.samples[M_UPLOAD_GPU], times.microseconds[GPU_UPLOAD]);
    if (times.microseconds[GPU_DRAW] >= 0) samples_add(&app.samples[M_DRAW_GPU], times.microseconds[GPU_DRAW]);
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
    sg_pass pass = target_pass();
    pass.action = (sg_pass_action){
        .colors[0] = {.load_action = SG_LOADACTION_CLEAR, .clear_value = {0.55f, 0.62f, 0.70f, 1.0f}},
        .depth = {.load_action = SG_LOADACTION_CLEAR, .clear_value = 1.0f},
    };
    sg_begin_pass(&pass);
    gpu_timer_begin(&app.gpu, GPU_DRAW);
    render_draw(&app.renderer, &view, &camera, app.crowd.origin, (float)target_width() / (float)target_height());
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
        if (!shot_save(path, target_width(), target_height())) {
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

    if (app.options.mode == MODE_SHOTS && app.shot == director_shot_count) quit();
    // The last measured frame's GPU times arrive a ring later.
    if (app.options.mode == MODE_FRAMES && app.frame == app.options.warmup + app.options.measure + GPU_TIMER_RING) {
        if (!write_report()) app.exit_code = 1;
        quit();
    }
}

static void event(const sapp_event *e) {
    if (e->type == SAPP_EVENTTYPE_KEY_DOWN && e->key_code == SAPP_KEYCODE_ESCAPE) sapp_quit();
}

static void cleanup(void) {
    if (sg_isvalid()) {
        gpu_timer_shutdown(&app.gpu);
        render_shutdown(&app.renderer);
        sg_shutdown();
    }
    crowd_destroy(&app.crowd);
    for (int m = 0; m < MEASURES; m++) samples_free(&app.samples[m]);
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
    return options->count > 0 && options->warmup >= 0 && options->measure > 0 &&
           !(options->headless && options->mode == MODE_WINDOW);
}

static int run_headless(void) {
    if (!headless_open()) return EXIT_NO_HEADLESS_GPU;
    init();
    while (!app.quitting) {
        frame();
        // Hands the frame to the GPU, as a window's present would.
        glFlush();
    }
    cleanup();
    headless_close();
    return app.exit_code;
}

int main(int argc, char **argv) {
    if (!parse(argc, argv, &app.options)) {
        fprintf(stderr, "usage: actors-client <mobs dir> [--frames TSV | --shots DIR] [--headless] [--count N] [--warmup N] [--measure N]\n");
        return 2;
    }
    if (app.options.mode == MODE_SHOTS && mkdir(app.options.target, 0777) != 0 && errno != EEXIST) {
        fprintf(stderr, "shots: cannot make %s: %s\n", app.options.target, strerror(errno));
        return 1;
    }
    if (app.options.headless) return run_headless();
    sapp_run(&(sapp_desc){
        .init_cb = init,
        .frame_cb = frame,
        .cleanup_cb = cleanup,
        .event_cb = event,
        .width = WIDTH,
        .height = HEIGHT,
        // Frame timings measure the work, not the display's refresh.
        .swap_interval = app.options.mode == MODE_WINDOW ? 1 : 0,
        .window_title = "mork actors spike",
        .logger.func = slog_func,
    });
    return app.exit_code;
}
