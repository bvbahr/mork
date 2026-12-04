/* The windowed client: the visit, shown as text. One core pump per frame.
   With --shot PATH it saves a screenshot once the visit is done, then quits. */

#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>

#include "gpu.h"
#include "launch.h"
#include "mork_core.h"
#include "platform.h"
#include "report.h"
#include "shot.h"
#include "sokol_app.h"
#include "sokol_gfx.h"
#include "sokol_glue.h"
#include "sokol_log.h"
#include "visit.h"
/* After sokol_gfx.h, which it builds on. */
#include "sokol_debugtext.h"

/* Frames the finished visit stays on screen before the shot, so the last state is drawn. */
constexpr int FRAMES_AFTER_DONE = 5;
constexpr float TEXT_SCALE = 0.67f;
#define DEFAULT_CRASH_LOG "mork-crash.log"

static const char *state_name(MorkConnState state)
{
    switch (state) {
    case MorkConnState_Idle:
        return "idle";
    case MorkConnState_Connecting:
        return "connecting";
    case MorkConnState_Connected:
        return "connected";
    case MorkConnState_Closing:
        return "closing";
    case MorkConnState_Closed:
        return "closed";
    case MorkConnState_Failed:
        return "failed";
    case MorkConnState_Declined:
        return "declined";
    }
    return "unknown";
}

static struct {
    Options options;
    MorkSettings settings;
    Host host;
    Visit visit;
    /* Frames begun, and when the last one began. */
    uint64_t frames;
    uint64_t frame_start_ns;
    int frames_after_done;
    bool shot_failed;
    bool core_refused;
} app;

static void init(void)
{
    /* What the window and its graphics context took, apart from the rest of the first frame. */
    report_launch_mark("launch-to-init");
    sg_setup(&(sg_desc){ .environment = sglue_environment(), .logger.func = slog_func });
    sdtx_setup(&(sdtx_desc_t){ .fonts[0] = sdtx_font_kc853(), .logger.func = slog_func });
    gpu_report();
    gpu_timer_init();
    if (!host_open(&app.host, &app.options, &app.settings)) {
        sapp_quit();
        return;
    }
    visit_init(&app.visit, app.host.core, app.options.address, visit_ticks(&app.options, &app.settings),
               &app.settings);
}

static void draw_text(const MorkView *view)
{
    sdtx_canvas(sapp_widthf() * TEXT_SCALE, sapp_heightf() * TEXT_SCALE);
    sdtx_origin(1.0f, 1.0f);
    sdtx_color3b(255, 255, 255);
    sdtx_printf("mork: C + sokol client, Rust core over QUIC\n\n");
    sdtx_printf("connection : %s\n", state_name(view->state));
    sdtx_printf("server     : %s, %" PRIu32 " ticks a second\n", app.options.address, view->server_tick_hz);
    sdtx_printf("ticks      : %" PRIu64 " heard, up to %" PRIu64 "\n", view->ticks_received, view->last_server_tick);
    sdtx_printf("chunks     : %" PRIu32 " held of %" PRIu32 " wanted\n", view->world.chunks_resident,
                view->world.chunks_wanted);
    sdtx_printf("link       : %" PRIu64 " bytes sent, %" PRIu64 " received, %" PRIu64 " dropped\n\n",
                view->link.bytes_sent, view->link.bytes_received, view->link.datagrams_dropped);
    for (int i = 0; visit_log_line(&app.visit, i) != nullptr; i++) {
        sdtx_printf("%s\n", visit_log_line(&app.visit, i));
    }
    if (visit_done(&app.visit)) {
        sdtx_color3b(app.visit.ok ? 110 : 240, app.visit.ok ? 230 : 90, app.visit.ok ? 110 : 90);
        sdtx_printf("\nvisit %s\n", app.visit.ok ? "complete" : "FAILED");
    }
}

static void frame(void)
{
    if (app.host.core == nullptr) {
        return;
    }
    /* The scopes count the main thread's CPU, as the budget does: the driver makes a frame wait
       for the screen inside whichever call first needs the GPU, and that wait is no system's. */
    MorkCore *core = app.host.core;
    uint64_t start = now_ns();
    CpuScope whole = cpu_scope_begin();
    if (app.frames > 0) {
        report_timing(core, MorkTiming_FrameInterval, start - app.frame_start_ns);
    }
    if (app.frames == 1) {
        /* The first frame is on the screen once the second begins: sokol presents after each. */
        report_launch_mark("launch-to-first-frame");
    }
    app.frames++;
    app.frame_start_ns = start;

    MorkResult pumped = mork_core_pump(core);
    const MorkView *view = mork_core_view(core);
    if (pumped != MorkResult_Ok || view == nullptr) {
        fprintf(stderr, "the core refused a frame (result %u)\n", (unsigned)pumped);
        app.core_refused = true;
        sapp_request_quit();
        return;
    }
    CpuScope visit = cpu_scope_begin();
    visit_step(&app.visit);
    cpu_scope_end(core, MorkTiming_Visit, visit);

    uint64_t gpu_ns = 0;
    if (gpu_timer_begin(&gpu_ns)) {
        report_timing(core, MorkTiming_Gpu, gpu_ns);
    }
    sg_begin_pass(&(sg_pass){
        .action = { .colors[0] = { .load_action = SG_LOADACTION_CLEAR, .clear_value = { 0.06f, 0.07f, 0.10f, 1.0f } } },
        .swapchain = sglue_swapchain(),
    });
    CpuScope draw = cpu_scope_begin();
    draw_text(view);
    sdtx_draw();
    cpu_scope_end(core, MorkTiming_Draw, draw);
    sg_end_pass();
    gpu_timer_end();

    if (visit_done(&app.visit) && ++app.frames_after_done == FRAMES_AFTER_DONE && app.options.shot_path != nullptr) {
        app.shot_failed = !shot_save(app.options.shot_path, sapp_width(), sapp_height());
        if (app.shot_failed) {
            fprintf(stderr, "the shot failed\n");
        }
        sapp_request_quit();
    }
    sg_commit();
    cpu_scope_end(core, MorkTiming_Frame, whole);
}

static void cleanup(void)
{
    bool failed = app.host.core == nullptr || !visit_done(&app.visit) || !app.visit.ok || app.shot_failed || app.core_refused;
    /* Shut down first, so that the frames whose results were never read count as untimed. */
    gpu_timer_shutdown();
    if (app.host.core != nullptr) {
        report_timings(app.host.core);
        printf("untimed gpu frames: %" PRIu64 " of %" PRIu64 "\n", gpu_timer_dropped(), app.frames);
    }
    if (host_close(&app.host)) {
        visit_release(&app.visit);
    }
    sdtx_shutdown();
    sg_shutdown();
    /* The exit status tells scripts whether the visit held, even though sokol owns main. */
    if (app.options.shot_path != nullptr && failed) {
        exit(1);
    }
}

sapp_desc sokol_main(int argc, char *argv[])
{
    if (!options_parse(&app.options, argc, argv, DEFAULT_CRASH_LOG)) {
        exit(2);
    }
    /* The window opens before init runs, so its size is read from the content here. */
    if (!settings_load(&app.options, &app.settings)) {
        exit(1);
    }
    return (sapp_desc){
        .init_cb = init,
        .frame_cb = frame,
        .cleanup_cb = cleanup,
        .width = (int)app.settings.window_width,
        .height = (int)app.settings.window_height,
        .window_title = "mork",
        .logger.func = slog_func,
    };
}
