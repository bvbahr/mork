// The spike's client: a sokol window whose ImGui UI comes from a Janet script's tree. Intents the
// UI emits go to stdout, one per line.
#include <stdio.h>
#include <stdlib.h>

#include "cimgui.h"
#include "sokol_app.h"
#include "sokol_gfx.h"
#include "sokol_glue.h"
#include "sokol_imgui.h"
#include "sokol_log.h"

#include "janet_host.h"
#include "options.h"
#include "shot.h"
#include "ui_tree.h"
#include "view_model.h"

// The frame a shot's click is injected on: by then the button has been laid out and located.
enum { CLICK_FRAME = 4 };

static struct {
    Options options;
    ViewModel view_model;
    UiWalk walk;
    int frame_index;
    bool click_injected;
} app;

static void print_intent(Janet intent, void *user) {
    (void)user;
    printf("%s\n", (const char *)janet_formatc("%n", intent));
    fflush(stdout);
}

static void init(void) {
    sg_setup(&(sg_desc){.environment = sglue_environment(), .logger.func = slog_func});
    simgui_setup(&(simgui_desc_t){.logger.func = slog_func});
    janet_host_init(app.options.script_path);
    app.view_model = (ViewModel){.player_name = "Ana", .item_count = 3};
    app.walk = (UiWalk){.emit = print_intent, .locate_id = app.options.click_id};
}

static void cleanup(void) {
    janet_host_shutdown();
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
    if (!app.walk.located) {
        fprintf(stderr, "--click: no button with id %s\n", app.options.click_id);
        return;
    }
    ImGuiIO *io = igGetIO();
    ImGuiIO_AddMousePosEvent(io, app.walk.located_x, app.walk.located_y);
    ImGuiIO_AddMouseButtonEvent(io, 0, true);
    ImGuiIO_AddMouseButtonEvent(io, 0, false);
}

static void draw_script_error(const char *message) {
    igSetNextWindowPos((ImVec2){10, 10}, ImGuiCond_FirstUseEver);
    if (igBegin("UI script error", NULL, 0)) {
        igTextColored((ImVec4){1.0f, 0.35f, 0.35f, 1.0f}, "%s", message);
    }
    igEnd();
}

static void draw_ui(void) {
    Janet tree;
    if (janet_host_frame(&app.view_model, &tree)) {
        ui_tree_draw(tree, &app.walk);
    } else {
        draw_script_error(janet_host_error());
    }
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
