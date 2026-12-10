#include "ui_window.h"

#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "platform.h"
#include "report.h"
#include "sokol_gfx.h"
#include "sokol_log.h"
/* After the headers it builds on. */
#include "cimgui.h"
#include "sokol_imgui.h"

/* How long closing waits for the script to finish its frame. */
constexpr uint32_t STOP_WAIT_MS = 1000;
constexpr size_t WHY_BYTES = 512;
/* A verb of the command line's clicks, as long as it may be to name one. */
constexpr size_t VERB_BYTES = 16;

/* --- the command line's clicks --------------------------------------------------------------- */

/* The intent the next of `clicks` names, its length written to `length`; UI_INTENT_NONE when the
   verb is no intent's. */
static UiIntent next_click(const char *clicks, size_t *length)
{
    *length = strcspn(clicks, ",");
    for (int i = UI_INTENT_NONE + 1; i < UI_INTENTS; i++) {
        if (strlen(UI_INTENT_VERBS[i]) == *length && strncmp(clicks, UI_INTENT_VERBS[i], *length) == 0) {
            return (UiIntent)i;
        }
    }
    return UI_INTENT_NONE;
}

static bool clicks_valid(const char *clicks)
{
    for (const char *at = clicks; at != nullptr && *at != '\0';) {
        size_t length;
        if (next_click(at, &length) == UI_INTENT_NONE) {
            fprintf(stderr, "ui: --ui-clicks names '%.*s', which no button asks for\n",
                    (int)(length < VERB_BYTES ? length : VERB_BYTES), at);
            return false;
        }
        at += length + (at[length] == ',');
    }
    return true;
}

static bool clicks_made(const UiWindow *ui)
{
    return ui->clicks == nullptr || *ui->clicks == '\0';
}

bool ui_window_settled(const UiWindow *ui)
{
    return clicks_made(ui) && (ui->stopped || ui->rendered_revision == ui->model.revision);
}

/* Presses the button of the next click once the last frame drew it, and lets go the frame after,
   through Dear ImGui's input as the player's mouse would. */
static void click(UiWindow *ui)
{
    if (clicks_made(ui)) {
        return;
    }
    size_t length;
    UiIntent intent = next_click(ui->clicks, &length);
    if (ui->pressing) {
        simgui_add_mouse_button_event(0, false);
        ui->pressing = false;
        ui->held = 0;
        ui->clicked_revision = ui->model.revision;
        ui->clicks += length + (ui->clicks[length] == ',');
        printf("ui: clicked %s\n", UI_INTENT_VERBS[intent]);
        fflush(stdout);
    } else if (ui->rendered_revision > ui->clicked_revision && ui->rendered.pressable[intent]) {
        /* A window that has just appeared may still be fitting itself to what it holds, and move
           its button: the press waits until the button stands where it stood the frame before. */
        const float *at = ui->rendered.at[intent];
        bool steady = at[0] == ui->aim[0] && at[1] == ui->aim[1];
        ui->aim[0] = at[0];
        ui->aim[1] = at[1];
        if (!steady || ui->held < ui->hold) {
            ui->held += steady;
            return;
        }
        simgui_add_mouse_pos_event(at[0], at[1]);
        simgui_add_mouse_button_event(0, true);
        ui->pressing = true;
    }
}

/* --- open and close -------------------------------------------------------------------------- */

/* The UI mod's settings and script, compiled; nullptr, after saying why, when the content has none
   that loads. */
static char *load_mod(const Options *options, MorkUiSettings *settings, size_t *bytecode_bytes)
{
    uint8_t *script = malloc(MORK_UI_SCRIPT_BYTES);
    if (script == nullptr) {
        fprintf(stderr, "ui: no memory to read the UI script into\n");
        return nullptr;
    }
    char why[WHY_BYTES] = "";
    MorkResult loaded =
        mork_core_load_ui(options->content_dir, settings, script, MORK_UI_SCRIPT_BYTES, why, sizeof why);
    char *bytecode = nullptr;
    if (loaded == MorkResult_Ok) {
        bytecode = ui_host_compile((const char *)script, settings->script_bytes, bytecode_bytes);
    } else {
        fprintf(stderr, "ui: the content's UI mod does not load (result %u): %s\n", (unsigned)loaded, why);
    }
    free(script);
    return bytecode;
}

bool ui_window_open(UiWindow *ui, const Options *options)
{
    *ui = (UiWindow){ .clicks = options->ui_clicks, .hold = options->ui_hold_frames };
    if (!clicks_valid(options->ui_clicks)) {
        return false;
    }
    MorkUiSettings settings = {};
    size_t bytecode_bytes = 0;
    char *bytecode = load_mod(options, &settings, &bytecode_bytes);
    if (bytecode == nullptr) {
        return false;
    }
    ui->look = settings.look;
    UiHostConfig config = {
        .script_name = settings.script_name,
        .bytecode = bytecode,
        .bytecode_bytes = bytecode_bytes,
        .script_heap_bytes = settings.script_heap_bytes,
        .script_keeps_bytes = settings.script_keeps_bytes,
        .frame_budget_ns = settings.frame_budget_ns,
        .window_frames = settings.window_frames,
        .load_budget_ns = settings.load_budget_ns,
        .grace_ns = settings.grace_ns,
    };
    /* The host first, then Dear ImGui's heap. */
    size_t host_bytes = ui_host_footprint(&config);
    ui->block_bytes = host_bytes + settings.draw_heap_bytes;
    ui->block = block_alloc(ui->block_bytes, UI_HOST_ALIGNMENT);
    if (ui->block == nullptr) {
        fprintf(stderr, "ui: no memory for the UI's block of %zu bytes\n", ui->block_bytes);
        ui_host_free_bytecode(bytecode);
        return false;
    }
    if (!ui_pool_init(&ui->draw_pool, (unsigned char *)ui->block + host_bytes, settings.draw_heap_bytes)) {
        fprintf(stderr, "ui: ui.json's draw heap of %" PRIu64 " KiB is too small for a pool\n",
                settings.draw_heap_bytes >> 10);
        ui_window_close(ui);
        ui_host_free_bytecode(bytecode);
        return false;
    }
    char why[WHY_BYTES] = "";
    ui->host = ui_host_start(ui->block, host_bytes, &config, why, sizeof why);
    ui_host_free_bytecode(bytecode);
    if (ui->host == nullptr) {
        fprintf(stderr, "ui: the UI script did not start: %s\n", why);
        ui_window_close(ui);
        return false;
    }
    ui_render_allocate_from(&ui->draw_pool);
    simgui_setup(&(simgui_desc_t){ .no_default_font = true, .logger.func = slog_func });
    ui->imgui = true;
    if (!ui_render_configure(&ui->look)) {
        ui_window_close(ui);
        return false;
    }
    report_block_frozen("ui", ui->block_bytes);
    return true;
}

void ui_window_close(UiWindow *ui)
{
    if (ui->imgui) {
        simgui_shutdown();
        ui->imgui = false;
    }
    if (ui->host != nullptr && !ui_host_stop(ui->host, STOP_WAIT_MS)) {
        /* The thread may still run in the block, which is then never the client's again. */
        ui->block = nullptr;
    }
    ui->host = nullptr;
    if (ui->block != nullptr) {
        block_free(ui->block);
        report_block_freed(ui->block_bytes);
        ui->block = nullptr;
    }
}

/* --- frames ---------------------------------------------------------------------------------- */

static UiStage stage_of(const UiWindow *ui, const Visit *visit)
{
    switch (visit->stage) {
    case VISIT_CONNECT:
    case VISIT_JOIN:
        return UI_STAGE_CONNECTING;
    case VISIT_TRUST:
        return UI_STAGE_TRUST;
    case VISIT_FORGET:
        return UI_STAGE_FORGETTING;
    case VISIT_DONE:
        if (!visit_can_retry(visit)) {
            return UI_STAGE_PLAYING;
        }
        /* A known servers file that could not be read or written comes first: forgetting a key
           can fail for it too, and the player is to mend it before anything else. */
        if (visit->failure == MorkFailure_Pins) {
            return UI_STAGE_KNOWN_SERVERS_UNUSABLE;
        }
        if (visit->failure == MorkFailure_Cache) {
            return UI_STAGE_CACHE_UNUSABLE;
        }
        if (visit->trust.verdict == MorkTrustVerdict_Changed) {
            if (visit->forgotten) {
                return UI_STAGE_FORGOTTEN;
            }
            return ui->known_server_shown ? UI_STAGE_KNOWN_SERVER : UI_STAGE_CHANGED;
        }
        if (visit->trust.verdict == MorkTrustVerdict_Refused) {
            return UI_STAGE_UNTRUSTED;
        }
        return visit->decline != MorkDecline_None ? UI_STAGE_DECLINED : UI_STAGE_FAILED;
    case VISIT_LISTEN:
    case VISIT_LEAVE:
        return UI_STAGE_PLAYING;
    }
    return UI_STAGE_PLAYING;
}

/* Why the core did not start, as the view model shows it. */
static UiViewModel not_started(const UiWindow *ui)
{
    MorkStartFailure kind = ui->host_failure.kind;
    UiViewModel now = { .stage = UI_STAGE_NOT_STARTED, .start_failure = kind, .start_result = ui->host_failure.result };
    snprintf(now.start_reason, sizeof now.start_reason, "%s", ui->start_failure_texts[kind].chars);
    if (kind == MorkStartFailure_KeyUnusable) {
        snprintf(now.player_folder, sizeof now.player_folder, "%s", ui->player_folder);
    }
    return now;
}

/* The visit as it stands, as the view model shows it. */
static UiViewModel visiting(UiWindow *ui, const Visit *visit)
{
    /* The known server is shown over the join that ended, and leaves with it. */
    if (visit->stage != VISIT_DONE && visit->stage != VISIT_FORGET) {
        ui->known_server_shown = false;
    }
    UiViewModel now = { .stage = stage_of(ui, visit), .decline = visit->decline };
    snprintf(now.address, sizeof now.address, "%s", visit->address);
    if (now.stage == UI_STAGE_DECLINED) {
        snprintf(now.reason, sizeof now.reason, "%s", visit->decline_texts[visit->decline].chars);
    }
    if (now.stage == UI_STAGE_TRUST || now.stage == UI_STAGE_CHANGED || now.stage == UI_STAGE_UNTRUSTED) {
        snprintf(now.key, sizeof now.key, "%s", visit->trust.offered);
    }
    if (now.stage == UI_STAGE_CHANGED || now.stage == UI_STAGE_KNOWN_SERVER) {
        snprintf(now.pinned, sizeof now.pinned, "%s", visit->trust.pinned);
    }
    if (now.stage == UI_STAGE_KNOWN_SERVERS_UNUSABLE) {
        snprintf(now.known_servers, sizeof now.known_servers, "%s", visit->known_servers);
    }
    return now;
}

/* The view model of the client as it stands, a new revision whenever it shows something else. */
static void observe(UiWindow *ui, const Visit *visit)
{
    UiViewModel now = ui->not_started ? not_started(ui) : visiting(ui, visit);
    if (ui->model.revision == 0 || !ui_view_model_same(&ui->model, &now)) {
        now.revision = ui->model.revision + 1;
        ui->model = now;
    }
}

void ui_window_show_known_server(UiWindow *ui, bool shown)
{
    ui->known_server_shown = shown;
}

void ui_window_show_not_started(UiWindow *ui, const HostFailure *failure, const MorkText *start_failure_texts,
                                const char *player_folder)
{
    ui->not_started = true;
    ui->host_failure = *failure;
    ui->start_failure_texts = start_failure_texts;
    ui->player_folder = player_folder;
}

bool ui_window_event(UiWindow *ui, const sapp_event *event)
{
    if (!ui->rendered.interactive) {
        return false;
    }
    simgui_handle_event(event);
    return true;
}

UiIntent ui_window_update(UiWindow *ui, MorkCore *core, const Visit *visit)
{
    CpuScope scope = cpu_scope_begin();
    observe(ui, visit);
    ui_host_post(ui->host, &ui->model);
    UiHostView view = ui_host_view(ui->host);
    for (uint32_t i = 0; core != nullptr && i < view.frames; i++) {
        report_timing(core, MorkTiming_UiScript, view.frame_cpu_ns[i]);
    }
    click(ui);
    simgui_new_frame(&(simgui_frame_desc_t){
        .width = sapp_width(),
        .height = sapp_height(),
        .delta_time = sapp_frame_duration(),
        .dpi_scale = sapp_dpi_scale(),
    });
    bool was_interactive = ui->rendered.interactive;
    ui->rendered = ui_render(&view, &ui->look);
    ui->rendered_revision = view.list->revision;
    ui->stopped = view.disabled;
    /* Input the UI stops taking mid-press must not stay held for its next screen. */
    if (was_interactive != ui->rendered.interactive) {
        simgui_add_focus_event(ui->rendered.interactive);
    }
    if (core != nullptr) {
        cpu_scope_end(core, MorkTiming_Ui, scope);
    }
    return ui->rendered.intent;
}

void ui_window_flush(const UiWindow *ui)
{
    if (ui->imgui) {
        simgui_flush();
    }
}

void ui_window_draw(const UiWindow *ui)
{
    if (ui->imgui) {
        simgui_draw();
    }
}
