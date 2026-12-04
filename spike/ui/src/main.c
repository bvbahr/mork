// The spike's client: a sokol window whose ImGui UI comes from a Janet script run on a thread of
// its own (ui_supervisor). This, the render thread, never touches Janet: it draws the latest list
// the script thread finished, whatever that thread is doing. Intents go to stdout, one per line.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "cimgui.h"
#include "sokol_app.h"
#include "sokol_gfx.h"
#include "sokol_glue.h"
#include "sokol_imgui.h"
#include "sokol_log.h"

#include "clocks.h"
#include "draw_list_render.h"
#include "frame_stats.h"
#include "node_id.h"
#include "options.h"
#include "shot.h"
#include "ui_supervisor.h"
#include "view_model.h"

// The first frame a shot's click may be injected on, once the button has been located.
enum { CLICK_FRAME = 4 };

// The UI script's share of the client's memory and CPU. A script frame may average about one
// frame at 60 Hz over 8 frames; past that it is interrupted, and 100 ms later abandoned.
static const UiSupervisorConfig SUPERVISOR = {
    .worker = {
        .block_size = (size_t)32 << 20,
        .soft_limit = (size_t)8 << 20,
        .max_source_bytes = (size_t)1 << 20,
        .window_frames = 8,
        .frame_budget_ms = 16.0,
    },
    .load_budget_ms = 200.0,
    .grace_ms = 100.0,
    .max_abandoned = 3,
    .stop_wait_ms = 500,
};

static struct {
    Options options;
    ViewModel view_model;
    DrawInput input;
    FrameStats draw;
    int frame_index;
    int64_t started_ns;
    bool click_injected;
    bool shot_taken;
} app;

static void init(void) {
    app.started_ns = clock_wall_ns();
    sg_setup(&(sg_desc){.environment = sglue_environment(), .logger.func = slog_func});
    simgui_setup(&(simgui_desc_t){.logger.func = slog_func});
    app.view_model = (ViewModel){.player_name = "Ana", .item_count = 3};
    if (app.options.click_id) {
        app.input.locate = true;
        app.input.locate_id = node_id_explicit(NODE_ID_KEYWORD, (const uint8_t *)app.options.click_id,
                                               strlen(app.options.click_id));
    }
    frame_stats_init(&app.draw, "draw list", 0);
    UiSupervisorConfig config = SUPERVISOR;
    config.worker.script_path = app.options.script_path;
    config.worker.stats = app.options.stats;
    ui_supervisor_init(&config);
}

static void cleanup(void) {
    ui_supervisor_shutdown();
    if (app.options.click_id && !app.click_injected) {
        fprintf(stderr, "--click: no button with id :%s was drawn\n", app.options.click_id);
    }
    if (app.options.stats) {
        printf("render thread, wall time:\n");
        frame_stats_print(&app.draw, stdout);
        ui_supervisor_print_stats(stdout);
    }
    simgui_shutdown();
    sg_shutdown();
}

static void event(const sapp_event *ev) {
    simgui_handle_event(ev);
}

// Queues a pointer move, press and release over the located button; ImGui takes them one per
// frame, so the button reports its click three frames later.
static void inject_click_if_due(void) {
    if (!app.options.click_id || app.click_injected || app.frame_index < CLICK_FRAME || !app.input.located) return;
    app.click_injected = true;
    ImGuiIO *io = igGetIO();
    ImGuiIO_AddMousePosEvent(io, app.input.located_x, app.input.located_y);
    ImGuiIO_AddMouseButtonEvent(io, 0, true);
    ImGuiIO_AddMouseButtonEvent(io, 0, false);
}

static void draw_status(const UiView *view) {
    const ImVec4 red = {1.0f, 0.35f, 0.35f, 1.0f};
    const ImVec4 amber = {1.0f, 0.75f, 0.3f, 1.0f};
    const char *cut = view->list->cut == DRAW_CUT_NODES ? "the UI is cut short: it has more nodes than the budget"
                    : view->list->cut == DRAW_CUT_TEXT  ? "the UI is cut short: it has more text than the budget"
                                                        : "";
    if (!view->error[0] && !view->notice[0] && !cut[0]) return;
    igSetNextWindowPos((ImVec2){10.0f, (float)sapp_height() - 150.0f}, ImGuiCond_Always);
    igSetNextWindowSize((ImVec2){560.0f, 0.0f}, ImGuiCond_Always);
    if (igBegin("UI script status###mork_ui_status", NULL, ImGuiWindowFlags_NoCollapse)) {
        igPushTextWrapPos(0.0f);
        if (view->error[0]) igTextColored(red, "%s", view->error);
        if (view->notice[0]) igTextColored(amber, "%s", view->notice);
        if (cut[0]) igTextColored(amber, "%s", cut);
        igPopTextWrapPos();
    }
    igEnd();
}

static void draw_ui(void) {
    UiView view = ui_supervisor_view();
    int64_t start = clock_wall_ns();
    draw_list_render(view.list, view.disabled, &app.input);
    frame_stats_record(&app.draw, clock_ns_to_ms(clock_wall_ns() - start));
    draw_status(&view);
    for (int i = 0; i < app.input.click_count; i++) ui_supervisor_click(app.input.clicks[i]);
    if (app.input.clicks_dropped) fprintf(stderr, "dropped %d clicks this frame\n", app.input.clicks_dropped);
}

static bool shot_due(void) {
    if (app.frame_index < app.options.frames) return false;
    if (app.options.seconds <= 0.0) return true;
    return clock_ns_to_ms(clock_wall_ns() - app.started_ns) >= app.options.seconds * 1000.0;
}

static void finish_shot_if_due(void) {
    if (!app.options.shot_path || app.shot_taken || !shot_due()) return;
    app.shot_taken = true;
    if (!shot_save(app.options.shot_path, sapp_width(), sapp_height())) {
        fprintf(stderr, "cannot save the shot to %s\n", app.options.shot_path);
    }
    sapp_request_quit();
}

static void frame(void) {
    app.frame_index++;
    simgui_new_frame(&(simgui_frame_desc_t){
        .width = sapp_width(),
        .height = sapp_height(),
        .delta_time = sapp_frame_duration(),
        .dpi_scale = sapp_dpi_scale(),
    });
    inject_click_if_due();
    ui_supervisor_frame(&app.view_model);
    draw_ui();
    simgui_flush();

    sg_begin_pass(&(sg_pass){
        .action = {.colors[0] = {.load_action = SG_LOADACTION_CLEAR, .clear_value = {0.12f, 0.13f, 0.15f, 1.0f}}},
        .swapchain = sglue_swapchain(),
    });
    simgui_draw();
    sg_end_pass();
    sg_commit();
    finish_shot_if_due();
}

sapp_desc sokol_main(int argc, char *argv[]) {
    if (!options_parse(argc, argv, &app.options)) exit(2);
    return (sapp_desc){
        .init_cb = init,
        .frame_cb = frame,
        .cleanup_cb = cleanup,
        .event_cb = event,
        .width = 800,
        .height = 600,
        .window_title = "mork ui spike",
        .logger.func = slog_func,
    };
}
