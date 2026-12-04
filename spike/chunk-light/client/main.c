/* The chunk-light client: streams, lights and draws the core's world through sokol.
     --view SCENE        show one scene in a window
     --shots DIR         visit every scene, save DIR/SCENE.png and check its light
     --check             visit every scene and check its light; fails on a darker pixel
     --frames TSV        time the scripted fly-through, per stage, into a TSV report
   --headless before the last three runs them offscreen on a hardware GPU through EGL, with no
   display or compositor to pace them; with no such GPU it exits 3. */

#include <math.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "sokol_gfx.h"
#include "sokol_log.h"

#define GL_GLEXT_PROTOTYPES
#include <GL/gl.h>

#include "chunk_light.h"
#include "check.h"
#include "clock.h"
#include "gpu.h"
#include "report.h"
#include "scene.h"
#include "shot.h"
#include "stream.h"
#include "surface.h"

/* The exit status of a headless run that found no hardware GPU at all, so scripts can fall back;
   a hardware GPU that fails is an ordinary failure. */
#define EXIT_NO_GPU 3

#define WIDTH 1280
#define HEIGHT 720
#define CHECK_WIDTH 640
#define CHECK_HEIGHT 360
#define FOV_Y 1.1f
/* Pools sized for the fly-through's path and the tour of scenes, as nothing unloads yet: a page is
   1 KB of vertices, so the pages take 64 MB. */
#define CHUNK_SLOTS 12288
#define COLUMN_SLOTS 4096
#define GPU_PAGES 65536
#define STAGING_BYTES (4u << 20)
/* Loading and meshing per frame, each: as much as a scene needs while it settles, a slice of a
   frame in flight. */
#define SETTLE_BUDGET_US 50000.0
#define FLIGHT_BUDGET_US 3000.0
/* Frames a settled scene is drawn before its shot, so the GPU has every upload. */
#define SETTLE_FRAMES 3
#define VIEW_DISTANCE ((float)(SCENE_RADIUS * CL_EDGE))
/* Fog closes before the nearest chunk streaming may not have loaded. */
#define FOG_DISTANCE ((float)((SCENE_RADIUS - 1) * CL_EDGE))
#define DIG_REACH 8.0f

typedef enum Mode { MODE_VIEW, MODE_SHOTS, MODE_CHECK, MODE_FRAMES } Mode;

typedef enum Phase { PHASE_LOAD, PHASE_MESH, PHASE_SETTLE, PHASE_CHECK } Phase;

/* What the fly-through measures, each a sample per frame. */
typedef enum Stage {
    STAGE_STREAM,
    STAGE_EDIT,
    STAGE_MESH,
    STAGE_STAGING,
    STAGE_CULL,
    STAGE_UPLOAD,
    STAGE_SUBMIT,
    STAGE_GPU_SHADOW,
    STAGE_GPU_MAIN,
    STAGE_FRAME,
    STAGE_DRAWS,
    STAGE_CHUNKS_LOADED,
    STAGE_CHUNKS_MESHED,
    STAGE_UPLOAD_BYTES,
    STAGE_VISIBLE_PAGES,
    STAGE_CHUNKS_DRAWN,
    STAGE_LIGHT_WRITES,
    STAGE_COUNT,
} Stage;

static const struct {
    const char *measure;
    const char *unit;
} STAGES[STAGE_COUNT] = {
    [STAGE_STREAM] = { "frame: stream load+light", "us" },
    [STAGE_EDIT] = { "frame: edit relight", "us" },
    [STAGE_MESH] = { "frame: remesh", "us" },
    [STAGE_STAGING] = { "frame: mesh to staging", "us" },
    [STAGE_CULL] = { "frame: cull", "us" },
    [STAGE_UPLOAD] = { "frame: upload copies", "us" },
    [STAGE_SUBMIT] = { "frame: render submit", "us" },
    [STAGE_GPU_SHADOW] = { "frame: gpu shadow pass", "us" },
    [STAGE_GPU_MAIN] = { "frame: gpu camera pass", "us" },
    [STAGE_FRAME] = { "frame: wall", "us" },
    [STAGE_DRAWS] = { "frame: draw calls", "count" },
    [STAGE_CHUNKS_LOADED] = { "frame: chunks loaded", "count" },
    [STAGE_CHUNKS_MESHED] = { "frame: chunks meshed", "count" },
    [STAGE_UPLOAD_BYTES] = { "frame: upload", "bytes" },
    [STAGE_VISIBLE_PAGES] = { "frame: visible pages", "count" },
    [STAGE_CHUNKS_DRAWN] = { "frame: chunks drawn", "count" },
    [STAGE_LIGHT_WRITES] = { "edit: light writes", "count" },
};

static struct {
    Mode mode;
    const char *out;
    const char *view_scene;
    int exit_code;
    /* GL_RENDERER and GL_VERSION, so every result names the GPU that produced it. */
    char renderer[512];

    ClWorld *world;
    Stream *stream;
    Scene scene;

    /* The tour of scenes, or the one viewed. */
    int scene_index;
    Phase phase;
    int settle;

    /* The fly-through. */
    int frame;
    bool flight_started;
    ClVoxel glowstick;
    double frame_start;
    Samples samples[STAGE_COUNT];
    double load_start;
    double first_load_us;

    float *levels;
    float *points;
} app;

static const char *current_scene(void)
{
    return app.mode == MODE_VIEW ? app.view_scene : scene_names[app.scene_index];
}

static ClChunkPos camera_chunk(void)
{
    return app.scene.camera.pos.chunk;
}

static GpuView gpu_view(void)
{
    SkyLook look = sky_look(app.scene.sky_level);
    return (GpuView){
        .camera_chunk = app.scene.camera.pos.chunk,
        .camera_offset = { app.scene.camera.pos.offset.x, app.scene.camera.pos.offset.y, app.scene.camera.pos.offset.z },
        .forward = camera_forward(&app.scene.camera),
        .fov_y = FOV_Y,
        .aspect = (float)surface_width() / (float)surface_height(),
        .view_distance = VIEW_DISTANCE,
        .sky_level = app.scene.sky_level,
        .sky_colour = look.light,
        .fog_colour = look.fog,
        .fog_distance = FOG_DISTANCE,
        .flashlight = app.scene.flashlight,
        .cone = app.scene.cone,
    };
}

static void draw(const GpuView *view)
{
    gpu_cull(view);
    gpu_flush();
    gpu_render(view, surface_swapchain());
}

static void place_scene(void)
{
    if (!scene_place(current_scene(), &app.scene)) {
        fprintf(stderr, "no scene '%s'; scenes:", current_scene());
        for (int i = 0; scene_names[i] != NULL; i++) {
            fprintf(stderr, " %s", scene_names[i]);
        }
        fprintf(stderr, "\n");
        app.exit_code = 2;
        surface_quit();
    }
    app.phase = PHASE_LOAD;
    app.settle = 0;
}

static void shoot(void)
{
    char path[4096];
    snprintf(path, sizeof path, "%s/%s.png", app.out, current_scene());
    if (!shot_save(path, surface_width(), surface_height())) {
        fprintf(stderr, "shot: could not write %s\n", path);
        app.exit_code = 1;
    }
}

/* The check's own frame: its view has the check target's aspect, so it culls and uploads its
   own page list, and the staging buffer takes one upload a frame. */
static void check_frame(void)
{
    /* What the shot's frame, the one before, drew. */
    GpuStats g = gpu_stats();
    printf("scene %-12s draws %u  chunks drawn %u  pages drawn %u (+%u shadow)  quads %u  pages in use %u\n",
           current_scene(), sg_query_stats().prev_frame.num_draw, g.chunks_drawn, g.visible_pages, g.shadow_pages,
           g.quads, g.pages_used);
    GpuView view = gpu_view();
    view.aspect = (float)CHECK_WIDTH / CHECK_HEIGHT;
    gpu_cull(&view);
    gpu_flush();
    gpu_render_check(&view, app.levels, app.points);
    CheckResult result = check_light(app.world, &app.scene, app.levels, app.points, CHECK_WIDTH, CHECK_HEIGHT);
    if (!check_report(current_scene(), &result)) {
        app.exit_code = 1;
    }
    app.scene_index++;
    if (scene_names[app.scene_index] == NULL) {
        surface_quit();
    } else {
        place_scene();
    }
}

/* One frame of a scene: stream it in, build it, mesh it, draw it, then shoot it and check it. */
static void scene_frame(void)
{
    if (app.phase == PHASE_CHECK) {
        check_frame();
        return;
    }
    if (app.phase == PHASE_LOAD) {
        stream_load(app.stream, camera_chunk(), SETTLE_BUDGET_US);
        if (stream_settled(app.stream)) {
            scene_build(current_scene(), app.world);
            app.phase = PHASE_MESH;
        }
    }
    double mesh_us;
    stream_remesh(app.stream, SETTLE_BUDGET_US, &mesh_us);
    if (app.phase == PHASE_MESH && stream_meshed(app.stream)) {
        app.phase = PHASE_SETTLE;
    }
    GpuView view = gpu_view();
    draw(&view);
    if (app.phase != PHASE_SETTLE || app.mode == MODE_VIEW || ++app.settle < SETTLE_FRAMES) {
        return;
    }
    if (app.mode == MODE_SHOTS) {
        shoot();
    }
    app.phase = PHASE_CHECK;
}

/* Makes the frame's edit, if it has one that lands; returns whether it did. */
static bool flight_edit(FlightAction action)
{
    if (action == FLIGHT_NONE) {
        return false;
    }
    ClEditStats stats = { 0 };
    ClStatus status;
    if (action == FLIGHT_REMOVE_GLOWSTICK) {
        status = cl_world_set_block(app.world, app.glowstick, ClBlock_Air, &stats);
    } else {
        Vec3 f = camera_forward(&app.scene.camera);
        ClHit hit = cl_world_raycast(app.world, app.scene.camera.pos, (ClVec3){ f.x, f.y, f.z }, DIG_REACH);
        if (!hit.hit) {
            fprintf(stderr, "flight: frame %d reaches nothing to edit\n", app.frame);
            return false;
        }
        if (action == FLIGHT_DIG) {
            status = cl_world_set_block(app.world, hit.voxel, ClBlock_Air, &stats);
        } else {
            app.glowstick = hit.before;
            status = cl_world_set_block(app.world, hit.before, ClBlock_Glowstick, &stats);
        }
    }
    if (status != ClStatus_Ok) {
        fprintf(stderr, "flight: frame %d edit failed (%d)\n", app.frame, (int)status);
        return false;
    }
    samples_push(&app.samples[STAGE_LIGHT_WRITES], stats.light_writes);
    return true;
}

static void write_frames_report(void)
{
    FILE *tsv = report_open(app.out, app.renderer);
    if (tsv == NULL) {
        app.exit_code = 1;
        return;
    }
    report_value(tsv, "frames: first load, before the flight", "ms", app.first_load_us / 1e3);
    for (int s = 0; s < STAGE_COUNT; s++) {
        report_samples(tsv, STAGES[s].measure, STAGES[s].unit, &app.samples[s]);
    }
    GpuStats g = gpu_stats();
    report_value(tsv, "frames: chunks loaded at the end", "count", cl_world_loaded_count(app.world));
    report_value(tsv, "frames: pages in use at the end", "count", g.pages_used);
    report_value(tsv, "frames: page high water", "count", g.page_high_water);
    report_value(tsv, "frames: quads at the end", "count", g.quads);
    fclose(tsv);
    printf("report %s\n", app.out);
}

/* One frame of the fly-through, every stage timed. */
static void flight_frame(void)
{
    if (!app.flight_started) {
        /* The start loads before the clock runs, as a client's would behind a loading screen. */
        if (app.load_start == 0.0) {
            app.load_start = clock_us();
        }
        flight_step(0, &app.scene);
        stream_load(app.stream, camera_chunk(), SETTLE_BUDGET_US);
        double mesh_us;
        stream_remesh(app.stream, SETTLE_BUDGET_US, &mesh_us);
        GpuView view = gpu_view();
        draw(&view);
        sg_commit();
        if (stream_settled(app.stream) && stream_meshed(app.stream)) {
            app.first_load_us = clock_us() - app.load_start;
            app.flight_started = true;
            app.frame_start = clock_us();
        }
        return;
    }
    if (app.frame == FLIGHT_FRAMES) {
        write_frames_report();
        surface_quit();
        return;
    }
    double now = clock_us();
    if (app.frame > 0) {
        samples_push(&app.samples[STAGE_FRAME], now - app.frame_start);
    }
    app.frame_start = now;

    FlightAction action = flight_step(app.frame, &app.scene);
    double t = clock_us();
    int loaded = stream_load(app.stream, camera_chunk(), FLIGHT_BUDGET_US);
    samples_push(&app.samples[STAGE_STREAM], clock_us() - t);
    samples_push(&app.samples[STAGE_CHUNKS_LOADED], loaded);

    t = clock_us();
    if (flight_edit(action)) {
        samples_push(&app.samples[STAGE_EDIT], clock_us() - t);
    }

    double mesh_us;
    t = clock_us();
    int meshed = stream_remesh(app.stream, FLIGHT_BUDGET_US, &mesh_us);
    samples_push(&app.samples[STAGE_MESH], mesh_us);
    samples_push(&app.samples[STAGE_STAGING], clock_us() - t - mesh_us);
    samples_push(&app.samples[STAGE_CHUNKS_MESHED], meshed);

    GpuView view = gpu_view();
    t = clock_us();
    gpu_cull(&view);
    samples_push(&app.samples[STAGE_CULL], clock_us() - t);
    t = clock_us();
    gpu_flush();
    samples_push(&app.samples[STAGE_UPLOAD], clock_us() - t);
    t = clock_us();
    gpu_render(&view, surface_swapchain());
    sg_commit();
    samples_push(&app.samples[STAGE_SUBMIT], clock_us() - t);

    sg_stats stats = sg_query_stats();
    if (app.frame > 0) {
        samples_push(&app.samples[STAGE_DRAWS], stats.prev_frame.num_draw);
        samples_push(&app.samples[STAGE_UPLOAD_BYTES], stats.prev_frame.size_copy_buffer_to_buffer);
    }
    GpuStats g = gpu_stats();
    samples_push(&app.samples[STAGE_VISIBLE_PAGES], g.visible_pages);
    samples_push(&app.samples[STAGE_CHUNKS_DRAWN], g.chunks_drawn);
    GpuTimes times;
    if (gpu_times(&times)) {
        if (times.shadow) {
            samples_push(&app.samples[STAGE_GPU_SHADOW], times.shadow_us);
        }
        samples_push(&app.samples[STAGE_GPU_MAIN], times.main_us);
    }
    app.frame++;
}

static void init(void)
{
    snprintf(app.renderer, sizeof app.renderer, "%s / %s", (const char *)glGetString(GL_RENDERER),
             (const char *)glGetString(GL_VERSION));
    printf("renderer %s\n", app.renderer);
    sg_setup(&(sg_desc){ .environment = surface_environment(), .logger.func = slog_func });
    sg_enable_stats();
    gpu_init(&(GpuConfig){
        .chunk_slots = CHUNK_SLOTS,
        .pages = GPU_PAGES,
        .staging_bytes = STAGING_BYTES,
        .check_width = CHECK_WIDTH,
        .check_height = CHECK_HEIGHT,
    });
    app.world = cl_world_new(SCENE_SEED, CHUNK_SLOTS, COLUMN_SLOTS);
    app.stream = stream_new(app.world, SCENE_RADIUS, CHUNK_SLOTS);
    app.levels = malloc((size_t)CHECK_WIDTH * CHECK_HEIGHT * 4 * sizeof(float));
    app.points = malloc((size_t)CHECK_WIDTH * CHECK_HEIGHT * 4 * sizeof(float));
    if (app.levels == NULL || app.points == NULL) {
        abort();
    }
    if (app.mode != MODE_FRAMES) {
        place_scene();
    }
}

static void frame(void)
{
    if (app.mode == MODE_FRAMES) {
        flight_frame();
        return;
    }
    scene_frame();
    sg_commit();
}

static void cleanup(void)
{
    gpu_shutdown();
    sg_shutdown();
    stream_free(app.stream);
    cl_world_free(app.world);
    free(app.levels);
    free(app.points);
    for (int s = 0; s < STAGE_COUNT; s++) {
        samples_free(&app.samples[s]);
    }
}

static void usage(void)
{
    fprintf(stderr, "usage: chunk-light-client (--view SCENE | [--headless] (--shots DIR | --check | --frames TSV))\n");
    exit(2);
}

int main(int argc, char *argv[])
{
    /* The log reads in order with stderr's when piped, the renderer line first. */
    setvbuf(stdout, NULL, _IOLBF, 0);
    bool headless = argc > 1 && strcmp(argv[1], "--headless") == 0;
    if (headless) {
        argc--;
        argv++;
    }
    if (argc == 3 && strcmp(argv[1], "--view") == 0 && !headless) {
        app.mode = MODE_VIEW;
        app.view_scene = argv[2];
    } else if (argc == 3 && strcmp(argv[1], "--shots") == 0) {
        app.mode = MODE_SHOTS;
        app.out = argv[2];
    } else if (argc == 2 && strcmp(argv[1], "--check") == 0) {
        app.mode = MODE_CHECK;
    } else if (argc == 3 && strcmp(argv[1], "--frames") == 0) {
        app.mode = MODE_FRAMES;
        app.out = argv[2];
    } else {
        usage();
    }
    SurfaceDesc desc = {
        .width = WIDTH,
        .height = HEIGHT,
        .title = "chunk-light",
        /* Timing wants every frame drawn as fast as it can be, not paced by the display. */
        .vsync = app.mode != MODE_FRAMES,
        .init = init,
        .frame = frame,
        .cleanup = cleanup,
    };
    if (!headless) {
        surface_run_window(&desc);
        return app.exit_code;
    }
    switch (surface_run_headless(&desc)) {
    case SURFACE_HEADLESS_DONE:
        return app.exit_code;
    case SURFACE_NO_GPU:
        return EXIT_NO_GPU;
    case SURFACE_GPU_FAILED:
        return 1;
    }
    unreachable();
}
