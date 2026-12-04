// The spike's client: a sokol window whose ImGui UI comes from a Janet script's tree. Intents the
// UI emits go to stdout, one per line.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "cimgui.h"
#include "sokol_app.h"
#include "sokol_gfx.h"
#include "sokol_glue.h"
#include "sokol_imgui.h"
#include "sokol_log.h"
#include "sokol_time.h"

#include "draw_list_render.h"
#include "frame_stats.h"
#include "janet_host.h"
#include "node_id.h"
#include "options.h"
#include "shot.h"
#include "view_model.h"

// The frame a shot's click is injected on: by then the button has been laid out and located.
enum { CLICK_FRAME = 4 };

// The UI script's share of the client's memory and time. The watchdog allows about one frame at
// 60 Hz, the hitch a runaway script may cost.
static const size_t SCRIPT_BLOCK_BYTES = (size_t)32 << 20;
static const size_t SCRIPT_SOFT_LIMIT_BYTES = (size_t)8 << 20;
static const double SCRIPT_FRAME_BUDGET_MS = 16.0;
static const double SCRIPT_LOAD_BUDGET_MS = 200.0;

static struct {
    Options options;
    void *script_block;
    ViewModel view_model;
    DrawList list;
    DrawInput input;
    FrameStats stats;
    int frame_index;
    bool click_injected;
} app;

static void init(void) {
    sg_setup(&(sg_desc){.environment = sglue_environment(), .logger.func = slog_func});
    simgui_setup(&(simgui_desc_t){.logger.func = slog_func});
    stm_setup();
    app.script_block = malloc(SCRIPT_BLOCK_BYTES);
    if (!app.script_block) {
        fprintf(stderr, "cannot allocate the script block\n");
        exit(1);
    }
    janet_host_init(app.options.script_path, &(JanetHostConfig){
        .block = app.script_block,
        .block_size = SCRIPT_BLOCK_BYTES,
        .soft_limit = SCRIPT_SOFT_LIMIT_BYTES,
        .frame_budget_ms = SCRIPT_FRAME_BUDGET_MS,
        .load_budget_ms = SCRIPT_LOAD_BUDGET_MS,
    });
    app.view_model = (ViewModel){.player_name = "Ana", .item_count = 3};
    if (app.options.click_id) {
        app.input.locate = true;
        app.input.locate_id = node_id_explicit(NODE_ID_KEYWORD, (const uint8_t *)app.options.click_id,
                                               strlen(app.options.click_id));
    }
}

static void cleanup(void) {
    if (app.options.stats) frame_stats_print(&app.stats, stdout);
    janet_host_shutdown();
    free(app.script_block);
    simgui_shutdown();
    sg_shutdown();
}

static void event(const sapp_event *ev) {
    simgui_handle_event(ev);
}

// Queues a pointer move, press and release over the located button; ImGui takes them one per
// frame, so the button reports its click three frames later.
static void inject_click_if_due(void) {
    if (!app.options.click_id || app.click_injected || app.frame_index < CLICK_FRAME) return;
    app.click_injected = true;
    if (!app.input.located) {
        fprintf(stderr, "--click: no button with id :%s\n", app.options.click_id);
        return;
    }
    ImGuiIO *io = igGetIO();
    ImGuiIO_AddMousePosEvent(io, app.input.located_x, app.input.located_y);
    ImGuiIO_AddMouseButtonEvent(io, 0, true);
    ImGuiIO_AddMouseButtonEvent(io, 0, false);
}

static void draw_script_error(const char *message) {
    igSetNextWindowPos((ImVec2){10, 10}, ImGuiCond_FirstUseEver);
    igSetNextWindowSize((ImVec2){560, 0}, ImGuiCond_FirstUseEver);
    if (igBegin("UI script error", NULL, 0)) {
        igPushTextWrapPos(0.0f);
        igTextColored((ImVec4){1.0f, 0.35f, 0.35f, 1.0f}, "%s", message);
        igPopTextWrapPos();
    }
    igEnd();
}

static void print_intents(void) {
    char intent[1024];
    for (int i = 0; i < app.input.click_count; i++) {
        if (janet_host_click(app.input.clicks[i], intent, sizeof intent)) printf("%s\n", intent);
    }
    if (app.input.clicks_dropped) fprintf(stderr, "dropped %d clicks this frame\n", app.input.clicks_dropped);
    fflush(stdout);
}

static double lap_ms(uint64_t *since) {
    return stm_ms(stm_laptime(since));
}

// A failed frame leaves the last good list, drawn disabled under the error.
static void draw_ui(void) {
    janet_host_reload_if_changed();
    uint64_t lap = stm_now();
    bool ok = janet_host_frame(&app.view_model, &app.list);
    frame_stats_record(&app.stats, PHASE_SCRIPT, lap_ms(&lap));
    draw_list_render(&app.list, !ok, &app.input);
    frame_stats_record(&app.stats, PHASE_WALK, lap_ms(&lap));
    if (ok) {
        print_intents();
    } else {
        draw_script_error(janet_host_error());
    }
    lap = stm_now();
    janet_host_end_frame();
    frame_stats_record(&app.stats, PHASE_GC, lap_ms(&lap));
    frame_stats_record_heap(&app.stats, janet_host_heap_live());
}

static void finish_shot_if_due(void) {
    if (!app.options.shot_path || app.frame_index != app.options.frames) return;
    if (!shot_save(app.options.shot_path, sapp_width(), sapp_height())) {
        fprintf(stderr, "cannot save the shot to %s\n", app.options.shot_path);
    }
    sapp_request_quit();
}

static void frame(void) {
    app.frame_index++;
    frame_stats_begin(&app.stats);
    simgui_new_frame(&(simgui_frame_desc_t){
        .width = sapp_width(),
        .height = sapp_height(),
        .delta_time = sapp_frame_duration(),
        .dpi_scale = sapp_dpi_scale(),
    });
    inject_click_if_due();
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
    if (app.options.stats && !app.options.shot_path && app.frame_index % FRAME_STATS_WINDOW == 0) {
        frame_stats_print(&app.stats, stdout);
    }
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
