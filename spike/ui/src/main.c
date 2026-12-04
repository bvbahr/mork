// The spike's client: a sokol window, or a headless shot, whose ImGui UI comes from scripts of one
// language (Janet or Luau, script_host.h), each run on a thread of its own (ui_supervisor): an
// always-on HUD and a panel, the inventory, shown on demand. This, the render thread, never
// touches a script's VM: it draws the latest list each
// script thread finished, whatever that thread is doing, and applies the intents they emit to its
// stand-in for the server's model (inventory_model). Intents also go to stdout, one per line.
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <GL/gl.h>

#include "cimgui.h"
#include "sokol_app.h"
#include "sokol_gfx.h"
#include "sokol_imgui.h"
#include "sokol_log.h"

#include "clocks.h"
#include "draw_list_render.h"
#include "frame_stats.h"
#include "imgui_window.h"
#include "inventory_model.h"
#include "options.h"
#include "shot.h"
#include "shot_input.h"
#include "surface.h"
#include "ui_supervisor.h"
#include "view_model.h"

// The status a headless run exits with when there is no hardware GPU, for its caller to run it
// in a window instead.
enum { EXIT_NO_GPU = 3 };

// Each UI script's share of the client's memory and CPU. A script frame may average about one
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

// Window names of one script are kept apart from another's by these.
enum { PANEL_SCOPE = 0, HUD_SCOPE = 1 };

// A script's UI: its supervisor, and what the render thread knows of it.
typedef struct Ui {
    const char *name;
    unsigned scope;
    UiSupervisor *sup;
    DrawInput input;
    FrameStats draw;
    FrameStats preview;  // judging, through the core, where one dragged item would land
} Ui;

static struct {
    Options options;
    ViewModel view_model;
    Ui panel, hud;
    bool panel_open;
    ShotInput shot_input;
    int frame_index;
    int64_t started_ns;
    int64_t last_frame_ns;
    bool shot_taken;
} app;

static void start_ui(Ui *ui, const char *name, unsigned scope, const char *script_path) {
    *ui = (Ui){.name = name, .scope = scope};
    frame_stats_init(&ui->draw, "draw list", 0);
    frame_stats_init(&ui->preview, "drop preview", 0);
    // Gestures look for their items in every UI.
    ui->input.locate = app.shot_input.locate;
    ui->input.locate_count = app.shot_input.locate_count;
    UiSupervisorConfig config = SUPERVISOR;
    config.worker.name = name;
    config.worker.script_path = script_path;
    config.worker.stats = app.options.stats;
    ui->sup = ui_supervisor_start(&config);
    if (!ui->sup) {
        fprintf(stderr, "out of memory for the %s\n", name);
        exit(1);
    }
}

// Says what draws the frames, for timings to be read against.
static void print_render_path(void) {
    printf("render: %s, %s\n", (const char *)glGetString(GL_RENDERER),
           surface_windowed() ? "in a window" : "headless on a hardware GPU through EGL");
}

static void init(void) {
    app.started_ns = clock_wall_ns();
    app.last_frame_ns = app.started_ns;
    sg_setup(&(sg_desc){.environment = surface_environment(), .logger.func = slog_func});
    simgui_setup(&(simgui_desc_t){.logger.func = slog_func});
    if (app.options.stats) print_render_path();
    // The panel is played with the keyboard too: Tab and the arrows move between items.
    igGetIO()->ConfigFlags |= ImGuiConfigFlags_NavEnableKeyboard;
    if (!inventory_model_seed(&app.view_model, app.options.content_path)) exit(1);
    if (!shot_input_init(&app.shot_input, &app.options.gesture)) exit(1);
    start_ui(&app.panel, "panel", PANEL_SCOPE, app.options.script_path);
    if (app.options.hud_path) start_ui(&app.hud, "hud", HUD_SCOPE, app.options.hud_path);
    // Without a HUD the panel is all there is to see.
    app.panel_open = !app.options.hud_path || app.options.open_inventory;
}

static void stop_ui(Ui *ui) {
    if (!ui->sup) return;
    ui_supervisor_stop(ui->sup);
    ui->sup = NULL;
}

static void print_ui_stats(const Ui *ui) {
    if (!ui->sup) return;
    printf("%s, render thread, wall time:\n", ui->name);
    frame_stats_print(&ui->draw, stdout);
    frame_stats_print(&ui->preview, stdout);
    ui_supervisor_print_stats(ui->sup, stdout);
}

static void cleanup(void) {
    if (app.options.shot_path) shot_input_check(&app.shot_input);
    if (app.options.stats) {
        print_ui_stats(&app.panel);
        print_ui_stats(&app.hud);
    }
    stop_ui(&app.panel);
    stop_ui(&app.hud);
    simgui_shutdown();
    sg_shutdown();
}

// --- the player -------------------------------------------------------------------------------

static void handle_key(sapp_keycode key) {
    // Not Tab, which moves the keyboard's focus.
    if (key == SAPP_KEYCODE_I && app.hud.sup) {
        app.panel_open = !app.panel_open;
    } else if (key >= SAPP_KEYCODE_1 && key <= SAPP_KEYCODE_8) {
        inventory_model_hold(&app.view_model, key - SAPP_KEYCODE_1);
    }
}

static void event(const sapp_event *ev) {
    imgui_window_event(ev);
    if (ev->type == SAPP_EVENTTYPE_KEY_DOWN && !ev->key_repeat && !igGetIO()->WantTextInput) handle_key(ev->key_code);
}

// Applies what the scripts asked of the model, as the server would.
static void apply_intents(Ui *ui) {
    Intent intent;
    while (ui->sup && ui_supervisor_intent(ui->sup, &intent)) {
        if (!inventory_model_apply(&app.view_model, &intent, clock_seconds())) {
            fprintf(stderr, "%s: the model refused an intent\n", ui->name);
        }
    }
}

// --- drawing ----------------------------------------------------------------------------------

static void draw_status(const UiView *views[], int count) {
    const ImVec4 red = {1.0f, 0.35f, 0.35f, 1.0f};
    const ImVec4 amber = {1.0f, 0.75f, 0.3f, 1.0f};
    bool any = false;
    for (int v = 0; v < count; v++) {
        any = any || views[v]->error[0] || views[v]->notice[0] || views[v]->list->cut != DRAW_CUT_NONE;
    }
    if (!any) return;
    igSetNextWindowPos((ImVec2){10.0f, igGetIO()->DisplaySize.y - 150.0f}, ImGuiCond_Always);
    igSetNextWindowSize((ImVec2){560.0f, 0.0f}, ImGuiCond_Always);
    if (igBegin("UI script status###mork_ui_status", NULL, ImGuiWindowFlags_NoCollapse)) {
        igPushTextWrapPos(0.0f);
        for (int v = 0; v < count; v++) {
            const UiView *view = views[v];
            const char *cut = view->list->cut == DRAW_CUT_NODES ? "the UI is cut short: it has more nodes than the budget"
                            : view->list->cut == DRAW_CUT_TEXT  ? "the UI is cut short: it has more text than the budget"
                                                                : "";
            if (view->error[0]) igTextColored(red, "%s", view->error);
            if (view->notice[0]) igTextColored(amber, "%s", view->notice);
            if (cut[0]) igTextColored(amber, "%s", cut);
        }
        igPopTextWrapPos();
    }
    igEnd();
}

static UiView draw_ui(Ui *ui) {
    UiView view = ui_supervisor_view(ui->sup);
    int64_t start = clock_wall_ns();
    draw_list_render(view.list, ui->scope, view.disabled, &ui->input);
    frame_stats_record(&ui->draw, clock_ns_to_ms(clock_wall_ns() - start));
    if (ui->input.previews > 0) frame_stats_record(&ui->preview, clock_ns_to_ms(ui->input.preview_ns) / ui->input.previews);
    for (int i = 0; i < ui->input.event_count; i++) ui_supervisor_event(ui->sup, &ui->input.events[i]);
    if (ui->input.events_dropped) fprintf(stderr, "%s: dropped %d events this frame\n", ui->name, ui->input.events_dropped);
    return view;
}

static void run_uis(void) {
    apply_intents(&app.panel);
    apply_intents(&app.hud);
    inventory_model_tick(&app.view_model, clock_seconds());
    // A hidden panel's script gets no frames, and so costs nothing.
    if (app.hud.sup) ui_supervisor_frame(app.hud.sup, &app.view_model);
    if (app.panel_open) ui_supervisor_frame(app.panel.sup, &app.view_model);

    UiView views[2];
    const UiView *shown[2];
    int count = 0;
    if (app.hud.sup) {
        views[count] = draw_ui(&app.hud);
        shown[count] = &views[count];
        count++;
    }
    if (app.panel_open) {
        views[count] = draw_ui(&app.panel);
        shown[count] = &views[count];
        count++;
    }
    draw_status(shown, count);
}

// Set by SIGUSR1: whoever started the shot has seen what it waited for.
static volatile sig_atomic_t shot_asked;

static void ask_for_shot(int signal) {
    (void)signal;
    shot_asked = 1;
}

static bool shot_due(void) {
    if (app.frame_index < app.options.frames) return false;
    if (shot_asked || app.options.seconds <= 0.0) return true;
    return clock_ns_to_ms(clock_wall_ns() - app.started_ns) >= app.options.seconds * 1000.0;
}

static void finish_shot_if_due(void) {
    if (!app.options.shot_path || app.shot_taken || !shot_due()) return;
    app.shot_taken = true;
    if (!shot_save(app.options.shot_path, surface_width(), surface_height())) {
        fprintf(stderr, "cannot save the shot to %s\n", app.options.shot_path);
    }
    surface_quit();
}

static void frame(void) {
    app.frame_index++;
    int64_t now = clock_wall_ns();
    // ImGui takes a frame of no time as a fault.
    double delta = clock_ns_to_ms(now - app.last_frame_ns) / 1000.0;
    app.last_frame_ns = now;
    simgui_new_frame(&(simgui_frame_desc_t){
        .width = surface_width(),
        .height = surface_height(),
        .delta_time = delta > 0.0 ? delta : 1e-6,
        .dpi_scale = surface_dpi_scale(),
    });
    shot_input_frame(&app.shot_input, app.frame_index);
    run_uis();
    if (surface_windowed()) imgui_window_cursor();
    simgui_flush();

    sg_begin_pass(&(sg_pass){
        .action = {.colors[0] = {.load_action = SG_LOADACTION_CLEAR, .clear_value = {0.12f, 0.13f, 0.15f, 1.0f}}},
        .swapchain = surface_swapchain(),
    });
    simgui_draw();
    sg_end_pass();
    sg_commit();
    finish_shot_if_due();
}

int main(int argc, char *argv[]) {
    if (!options_parse(argc, argv, &app.options)) return 2;
    if (app.options.shot_path) signal(SIGUSR1, ask_for_shot);
    SurfaceDesc desc = {
        .width = 1024,
        .height = 720,
        .title = "mork ui spike",
        .vsync = true,
        .init = init,
        .frame = frame,
        .cleanup = cleanup,
        .event = event,
    };
    if (!app.options.headless) {
        surface_run_window(&desc);
        return 0;
    }
    switch (surface_run_headless(&desc)) {
        case SURFACE_HEADLESS_DONE: return 0;
        case SURFACE_NO_GPU: return EXIT_NO_GPU;
        case SURFACE_GPU_FAILED: return 1;
    }
    return 1;
}
