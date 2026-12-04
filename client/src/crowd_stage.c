#include "crowd_stage.h"

#include <inttypes.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

#include "platform.h"
#include "shot.h"
#include "sokol_app.h"
#include "sokol_gfx.h"
#include "sokol_glue.h"
/* After sokol_gfx.h, which it builds on. */
#include "sokol_debugtext.h"

/* The crowd stands at this corner of the world; any place would do. */
static const MorkPosition CROWD_CORNER = { .chunk = { 0, 2, 0 }, .offset = { 0, 0, 0 } };
/* Each frame advances the actors by the same step, so runs compare frame for frame. */
constexpr float FRAME_SECONDS = 1.0f / 60.0f;
/* Frames before measuring, for the crowd's first attacks and the GPU's queries to get going. */
constexpr int64_t SETTLE_FRAMES = 120;
/* The camera circles the crowd slowly, seeing all of it from a little above. */
constexpr float ORBIT_RADIANS_PER_SECOND = 0.1f;
constexpr float ORBIT_START = 0.6f;
constexpr float CAMERA_FOV_Y = 1.0f;
constexpr float LOOK_AT_HEIGHT = 1.0f;
constexpr float TEXT_SCALE = 0.67f;
constexpr size_t REASON_CAPACITY = 256;

static const struct {
    const char *name;
    const char *unit;
} MEASURES[CROWD_MEASURES] = {
    [CROWD_SCRIPT] = { "cpu.actors.script", "ms" },
    [CROWD_PUMP] = { "cpu.actors.pump", "ms" },
    [CROWD_SUBMIT] = { "cpu.submit", "ms" },
    [CROWD_FRAME] = { "cpu.frame", "ms" },
    [CROWD_GPU_ACTORS] = { "gpu.actors", "ms" },
    [CROWD_GPU_GROUND] = { "gpu.ground", "ms" },
};

/* The GPU timer's stages; the actors' time is their upload and their draws together. */
enum { GPU_UPLOAD, GPU_GROUND, GPU_ACTORS };

static bool refused(MorkResult result, const char *what)
{
    if (result == MorkResult_Ok) {
        return false;
    }
    fprintf(stderr, "crowd: the core refused %s (result %u)\n", what, (unsigned)result);
    return true;
}

static void fail(CrowdStage *stage, const char *reason)
{
    fprintf(stderr, "crowd: %s\n", reason);
    stage->ok = false;
    stage->step = CROWD_DONE;
}

static double since_ms(uint64_t from_ns)
{
    return (double)(now_ns() - from_ns) / 1e6;
}

static bool load_content(CrowdStage *stage)
{
    const Options *options = stage->options;
    char why[REASON_CAPACITY] = "";
    MorkFootprint footprint = {};
    if (mork_core_content_footprint(options->content_dir, options->assets_dir, &footprint, why, sizeof why)
        != MorkResult_Ok) {
        fprintf(stderr, "crowd: the actors' content is unusable: %s\n", why);
        return false;
    }
    stage->content_block = block_alloc(footprint.bytes, footprint.alignment);
    if (stage->content_block == nullptr) {
        fprintf(stderr, "crowd: no memory for the content block\n");
        return false;
    }
    if (mork_core_content_load(stage->core, stage->content_block, footprint.bytes, options->content_dir,
                               options->assets_dir, why, sizeof why)
        != MorkResult_Ok) {
        fprintf(stderr, "crowd: the actors did not load: %s\n", why);
        return false;
    }
    printf("crowd: content block %zu bytes\n", footprint.bytes);
    return true;
}

static bool make_session_block(CrowdStage *stage)
{
    MorkAnnouncement announcement = {};
    MorkFootprint footprint = {};
    if (refused(mork_core_stub_announcement(&announcement), "the announcement")
        || refused(mork_core_session_footprint(stage->core, &stage->spec, &announcement, &footprint),
                   "the session's size")) {
        return false;
    }
    stage->session_block = block_alloc(footprint.bytes, footprint.alignment);
    if (stage->session_block == nullptr) {
        fprintf(stderr, "crowd: no memory for the session block\n");
        return false;
    }
    stage->session_bytes = footprint.bytes;
    printf("crowd: session block %zu bytes for %" PRIu32 " actors\n", footprint.bytes, stage->spec.actors);
    return true;
}

bool crowd_stage_init(CrowdStage *stage, MorkCore *core, const Options *options, const MorkSettings *settings)
{
    memset(stage, 0, sizeof *stage);
    stage->core = core;
    stage->options = options;
    stage->ok = true;
    stage->spec = settings->session;
    stage->spec.actors = options->crowd;
    stage->deadline_ms = now_ms() + settings->visit_timeout_ms;
    for (int measure = 0; measure < CROWD_MEASURES; measure++) {
        if (!samples_init(&stage->samples[measure], MEASURES[measure].name, MEASURES[measure].unit,
                          (int)options->crowd_frames)) {
            fprintf(stderr, "crowd: no memory for the samples\n");
            return false;
        }
    }
    if (!load_content(stage) || !make_session_block(stage)) {
        return false;
    }
    /* The widest row any kind needs is the bones of the largest body. */
    uint32_t kinds = 0;
    uint32_t bones = 0;
    if (refused(mork_core_actor_kinds(core, &kinds), "the kinds")) {
        return false;
    }
    for (uint32_t kind = 0; kind < kinds; kind++) {
        MorkActorMesh mesh = {};
        if (refused(mork_core_actor_mesh(core, kind, &mesh), "a mesh")) {
            return false;
        }
        bones = mesh.bones > bones ? mesh.bones : bones;
    }
    if (!actors_render_init(&stage->renderer, core, options->crowd, bones * MORK_FLOATS_PER_BONE)) {
        return false;
    }
    gpu_timer_init(&stage->timer);
    if (refused(mork_core_connect(core, options->address), "the connection")) {
        return false;
    }
    printf("crowd: connecting to %s\n", options->address);
    stage->step = CROWD_JOIN;
    return true;
}

static void begin(CrowdStage *stage)
{
    MorkAnnouncement announcement = {};
    if (refused(mork_core_stub_announcement(&announcement), "the announcement")
        || refused(mork_core_session_begin(stage->core, stage->session_block, stage->session_bytes, &stage->spec,
                                           &announcement),
                   "the session")) {
        fail(stage, "no session");
        return;
    }
    if (!crowd_spawn(&stage->crowd, stage->core, stage->options->crowd, CROWD_CORNER)) {
        fail(stage, "the crowd did not spawn");
        return;
    }
    printf("crowd: %" PRIu32 " actors spawned over %.0f m\n", stage->crowd.count, (double)stage->crowd.side);
    stage->step = CROWD_MEASURE;
}

static void leave(CrowdStage *stage)
{
    if (refused(mork_core_session_end(stage->core), "the session's end")
        || refused(mork_core_disconnect(stage->core), "leaving")) {
        fail(stage, "could not leave");
        return;
    }
    stage->step = CROWD_LEAVE;
}

/* Circles the crowd's centre, looking at it from a little above. */
static void place_camera(CrowdStage *stage)
{
    const Crowd *crowd = &stage->crowd;
    float angle = ORBIT_START + ORBIT_RADIANS_PER_SECOND * (float)crowd->time;
    float radius = crowd->side * 0.8f + 10.0f;
    float height = crowd->side * 0.35f + 4.0f;
    float away[3] = { sinf(angle) * radius, height, cosf(angle) * radius };
    if (refused(mork_position_moved(&crowd->centre, away[0], away[1], away[2], &stage->camera.eye), "the camera")) {
        return;
    }
    float toward[3] = { -away[0], LOOK_AT_HEIGHT - away[1], -away[2] };
    float length = sqrtf(toward[0] * toward[0] + toward[1] * toward[1] + toward[2] * toward[2]);
    for (int axis = 0; axis < 3; axis++) {
        stage->camera.forward[axis] = toward[axis] / length;
    }
    stage->camera.fov_y = CAMERA_FOV_Y;
}

static void draw_text(const CrowdStage *stage, uint32_t rows)
{
    sdtx_canvas(sapp_widthf() * TEXT_SCALE, sapp_heightf() * TEXT_SCALE);
    sdtx_origin(1.0f, 1.0f);
    sdtx_color3b(255, 255, 255);
    sdtx_printf("mork: %" PRIu32 " actors drawn\n\n", rows);
    for (int measure = 0; measure < CROWD_MEASURES; measure++) {
        sdtx_printf("%-18s %7.3f %s\n", MEASURES[measure].name, stage->shown[measure], MEASURES[measure].unit);
    }
}

/* The frame's work and its pass; the times go to `took`. */
static bool draw(CrowdStage *stage, uint64_t began_ns, double took[CROWD_MEASURES])
{
    uint64_t script_began = now_ns();
    if (!crowd_script(&stage->crowd, FRAME_SECONDS)) {
        return false;
    }
    took[CROWD_SCRIPT] = since_ms(script_began);
    place_camera(stage);
    uint64_t pump_began = now_ns();
    if (refused(mork_core_actors_pump(stage->core, FRAME_SECONDS, &stage->camera.eye), "the actors' pump")) {
        return false;
    }
    took[CROWD_PUMP] = since_ms(pump_began);
    MorkActorsView view = {};
    if (refused(mork_core_actors_view(stage->core, &view), "the actors' view")) {
        return false;
    }

    uint64_t submit_began = now_ns();
    GpuTimes gpu = gpu_timer_frame(&stage->timer, stage->frame);
    took[CROWD_GPU_ACTORS] = gpu.milliseconds[GPU_UPLOAD] + gpu.milliseconds[GPU_ACTORS];
    took[CROWD_GPU_GROUND] = gpu.milliseconds[GPU_GROUND];
    gpu_timer_begin(&stage->timer, GPU_UPLOAD);
    actors_render_upload(&stage->renderer, &view);
    gpu_timer_end(&stage->timer);

    float aspect = sapp_widthf() / sapp_heightf();
    sg_begin_pass(&(sg_pass){
        .action = { .colors[0] = { .load_action = SG_LOADACTION_CLEAR, .clear_value = { 0.55f, 0.62f, 0.70f, 1.0f } } },
        .swapchain = sglue_swapchain(),
    });
    gpu_timer_begin(&stage->timer, GPU_GROUND);
    actors_render_ground(&stage->renderer, &stage->camera, stage->crowd.centre, aspect);
    gpu_timer_end(&stage->timer);
    gpu_timer_begin(&stage->timer, GPU_ACTORS);
    actors_render_draw(&stage->renderer, &view, &stage->camera, aspect);
    gpu_timer_end(&stage->timer);
    draw_text(stage, view.rows);
    sdtx_draw();
    sg_end_pass();
    took[CROWD_SUBMIT] = since_ms(submit_began);
    took[CROWD_FRAME] = since_ms(began_ns);
    return true;
}

/* Prints the rows, and saves the shot of the frame just drawn when one is asked for. */
static bool report(CrowdStage *stage)
{
    printf("crowd-result actors %" PRIu32 " frames %" PRIu32 "\n", stage->crowd.count, stage->options->crowd_frames);
    samples_write_header(stdout);
    for (int measure = 0; measure < CROWD_MEASURES; measure++) {
        samples_write_row(stdout, &stage->samples[measure]);
    }
    fflush(stdout);
    const char *shot = stage->options->shot_path;
    return shot == nullptr || shot_save(shot, sapp_width(), sapp_height());
}

/* One measured frame: drawn, and its times kept once the crowd has settled. The last one is
   reported, and the stage leaves. */
static void measure(CrowdStage *stage, uint64_t began_ns)
{
    double took[CROWD_MEASURES] = {};
    if (!draw(stage, began_ns, took)) {
        fail(stage, "the crowd's frame was refused");
        return;
    }
    memcpy(stage->shown, took, sizeof took);
    stage->frame++;
    /* A GPU time is ready only once its frame is a ring behind, which the settling covers. */
    if (stage->frame <= SETTLE_FRAMES) {
        return;
    }
    for (int which = 0; which < CROWD_MEASURES; which++) {
        samples_add(&stage->samples[which], took[which]);
    }
    if (stage->samples[CROWD_FRAME].count < (int)stage->options->crowd_frames) {
        return;
    }
    if (!report(stage)) {
        fail(stage, "the shot failed");
        return;
    }
    leave(stage);
}

/* A frame with no crowd in it yet, or any more: what the stage is waiting for. */
static void draw_waiting(const char *what)
{
    sg_begin_pass(&(sg_pass){
        .action = { .colors[0] = { .load_action = SG_LOADACTION_CLEAR, .clear_value = { 0.06f, 0.07f, 0.10f, 1.0f } } },
        .swapchain = sglue_swapchain(),
    });
    sdtx_canvas(sapp_widthf() * TEXT_SCALE, sapp_heightf() * TEXT_SCALE);
    sdtx_origin(1.0f, 1.0f);
    sdtx_color3b(255, 255, 255);
    sdtx_printf("mork: crowd %s\n", what);
    sdtx_draw();
    sg_end_pass();
}

void crowd_stage_frame(CrowdStage *stage, uint64_t began_ns)
{
    const MorkView *view = mork_core_view(stage->core);
    if (view == nullptr) {
        fail(stage, "the core refused the view");
        return;
    }
    bool waiting = stage->step == CROWD_JOIN || stage->step == CROWD_LEAVE;
    if (waiting && now_ms() > stage->deadline_ms) {
        fail(stage, "timed out");
        return;
    }
    switch (stage->step) {
    case CROWD_JOIN:
        if (view->state == MorkConnState_Connected) {
            begin(stage);
        } else if (view->state == MorkConnState_Failed) {
            fail(stage, "could not join");
        }
        draw_waiting("joining");
        break;
    case CROWD_MEASURE:
        measure(stage, began_ns);
        break;
    case CROWD_LEAVE:
        if (view->state == MorkConnState_Closed && view->session == MorkSessionState_Absent) {
            printf("crowd: left\n");
            stage->step = CROWD_DONE;
        } else if (view->state == MorkConnState_Failed) {
            fail(stage, "the connection failed while leaving");
        }
        draw_waiting("measured, leaving");
        break;
    case CROWD_DONE:
        draw_waiting(stage->ok ? "done" : "FAILED");
        break;
    }
}

bool crowd_stage_done(const CrowdStage *stage)
{
    return stage->step == CROWD_DONE;
}

void crowd_stage_free(CrowdStage *stage)
{
    gpu_timer_shutdown(&stage->timer);
    actors_render_shutdown(&stage->renderer);
    crowd_free(&stage->crowd);
    for (int measure = 0; measure < CROWD_MEASURES; measure++) {
        samples_free(&stage->samples[measure]);
    }
    block_free(stage->session_block);
    block_free(stage->content_block);
    memset(stage, 0, sizeof *stage);
}
