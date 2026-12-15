#include "ui_window.h"

#include <inttypes.h>
#include <stdckdint.h>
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
/* What names a step that presses a key rather than a button. */
static const char KEY_STEP[] = "key:";
constexpr size_t KEY_STEP_BYTES = sizeof KEY_STEP - 1;
/* Frames a step waits at most, after a last step that asked the client for nothing, for the screen
   to show what it did: such a step may change nothing on it, as a key that moves the keyboard to a
   control. Dear ImGui takes a key in its own frame; what comes later is the client's answer to it
   (L-ZOUWXX64CTXKEWKL). */
constexpr uint32_t KEY_SETTLE_FRAMES = 10;
/* Frames a list is to have stood unchanged before a key's step is taken: a window that has just
   appeared fits itself to what it holds over its first frames. */
constexpr uint32_t KEY_STEADY_FRAMES = 3;

/* --- the command line's steps ---------------------------------------------------------------- */

/* The keys a step may press, by name: the devtools key, whichever key content gives it, the keys
   that move between a window's controls and press them, or a single digit 0-9 or capital letter
   A-Z (STEP_KEY_CODE, e.g. key:F for a tool's key). */
typedef enum : uint8_t {
    STEP_KEY_NONE,
    STEP_KEY_DEVTOOLS,
    STEP_KEY_UP,
    STEP_KEY_DOWN,
    STEP_KEY_TAB,
    STEP_KEY_SPACE,
    STEP_KEY_ENTER,
    STEP_KEY_ESCAPE,
    STEP_KEY_CODE,
} StepKey;

constexpr int STEP_KEYS = STEP_KEY_ESCAPE + 1;

static const struct {
    const char *name;
    sapp_keycode code;
} STEP_KEY_CODES[STEP_KEYS] = {
    [STEP_KEY_DEVTOOLS] = { "devtools", SAPP_KEYCODE_INVALID }, [STEP_KEY_UP] = { "up", SAPP_KEYCODE_UP },
    [STEP_KEY_DOWN] = { "down", SAPP_KEYCODE_DOWN },           [STEP_KEY_TAB] = { "tab", SAPP_KEYCODE_TAB },
    [STEP_KEY_SPACE] = { "space", SAPP_KEYCODE_SPACE },        [STEP_KEY_ENTER] = { "enter", SAPP_KEYCODE_ENTER },
    [STEP_KEY_ESCAPE] = { "escape", SAPP_KEYCODE_ESCAPE },
};

/* One of the command line's steps: a click on the button asking for `intent`, or a press of `key`. */
typedef struct Step {
    UiIntent intent;
    StepKey key;
    sapp_keycode key_code;
    const char *key_name;
    size_t key_name_length;
    size_t length;
} Step;

/* The next of `clicks`, its length with it; neither an intent nor a key when it names none. A tool's
   verb is no click's: the tools' toggles share it, and a step presses them by key. */
static Step next_step(const char *clicks)
{
    Step step = { .length = strcspn(clicks, ",") };
    if (step.length > KEY_STEP_BYTES && strncmp(clicks, KEY_STEP, KEY_STEP_BYTES) == 0) {
        size_t length = step.length - KEY_STEP_BYTES;
        for (int i = STEP_KEY_NONE + 1; i < STEP_KEYS; i++) {
            const char *name = STEP_KEY_CODES[i].name;
            if (strlen(name) == length && strncmp(clicks + KEY_STEP_BYTES, name, length) == 0) {
                step.key = (StepKey)i;
                step.key_name = name;
                step.key_name_length = length;
                return step;
            }
        }
        if (length == 1) {
            unsigned char ch = (unsigned char)clicks[KEY_STEP_BYTES];
            if ((ch >= '0' && ch <= '9') || (ch >= 'A' && ch <= 'Z')) {
                step.key = STEP_KEY_CODE;
                step.key_code = (sapp_keycode)ch;
                step.key_name = clicks + KEY_STEP_BYTES;
                step.key_name_length = 1;
            }
        }
        return step;
    }
    for (int i = UI_INTENT_NONE + 1; i < UI_INTENTS; i++) {
        if (i != UI_INTENT_TOOL && strlen(UI_INTENT_VERBS[i]) == step.length
            && strncmp(clicks, UI_INTENT_VERBS[i], step.length) == 0) {
            step.intent = (UiIntent)i;
        }
    }
    return step;
}

static bool clicks_valid(const char *clicks)
{
    for (const char *at = clicks; at != nullptr && *at != '\0';) {
        Step step = next_step(at);
        if (step.intent == UI_INTENT_NONE && step.key == STEP_KEY_NONE) {
            fprintf(stderr, "ui: --ui-clicks names '%.*s', which is no button's verb and no key:<up, down, tab,"
                            " space, enter, escape, devtools, 0-9 or A-Z>\n",
                    (int)(step.length < VERB_BYTES ? step.length : VERB_BYTES), at);
            return false;
        }
        at += step.length + (at[step.length] == ',');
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

bool ui_window_steps_left(const UiWindow *ui)
{
    return !clicks_made(ui);
}

/* Whether the screen shows what the last step did, so the next may be taken: a list drawn past the
   model the step pressed on; or, when it asked the client for nothing, the while to show it. */
static bool step_shown(const UiWindow *ui)
{
    return ui->rendered_revision > ui->clicked_revision || (!ui->step_asked && ui->since_step >= KEY_SETTLE_FRAMES);
}

/* Marks the step under way pressed, on the model it was pressed on: a key may change the model at
   once, as the devtools key does. */
static void step_pressed(UiWindow *ui)
{
    ui->pressing = true;
    ui->clicked_revision = ui->model.revision;
    ui->step_asked = false;
}

/* Lets go of the step under way, and moves on to the next. */
static void step_done(UiWindow *ui, Step step)
{
    ui->pressing = false;
    ui->held = 0;
    ui->since_step = 0;
    ui->step++;
    ui->clicks += step.length + (ui->clicks[step.length] == ',');
    if (step.key != STEP_KEY_NONE) {
        printf("ui: pressed %.*s\n", (int)step.key_name_length, step.key_name);
    } else {
        printf("ui: clicked %s\n", UI_INTENT_VERBS[step.intent]);
    }
    fflush(stdout);
}

/* Presses the button of a click once the last frame drew it, through Dear ImGui's input as the
   player's mouse would. */
static void press_button(UiWindow *ui, UiIntent intent)
{
    if (!step_shown(ui) || !ui->rendered.pressable[intent]) {
        return;
    }
    /* A window that has just appeared may still be fitting itself to what it holds, and move its
       button: the press waits until the button stands where it stood the frame before. */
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
    step_pressed(ui);
}

static sapp_keycode step_key_code(const UiWindow *ui, Step step)
{
    if (step.key == STEP_KEY_DEVTOOLS) {
        return (sapp_keycode)ui->devtools_key;
    }
    return step.key == STEP_KEY_CODE ? step.key_code : STEP_KEY_CODES[step.key].code;
}

/* A key as the player's keyboard gives it, to the UI's events (ui_window_event): the window's
   other keys, the walk's and the pointer's, are not given it, so a scripted run leaves them be. */
static void give_key(UiWindow *ui, sapp_keycode code, bool down)
{
    sapp_event event = {
        .type = down ? SAPP_EVENTTYPE_KEY_DOWN : SAPP_EVENTTYPE_KEY_UP,
        .key_code = code,
    };
    ui_window_event(ui, &event);
}

/* Presses the key of a step once the window would take it: the devtools key while the player is in
   the world, any other while the UI holds the input; and once the screen shows what the last step
   did, and has stood still. The key goes down once the frame is laid out (give_pressed_key). */
static void press_key(UiWindow *ui, StepKey key)
{
    bool taken = key == STEP_KEY_DEVTOOLS ? ui->input.devtools.in_world : ui_window_holds_input(ui);
    if (!taken || !step_shown(ui) || ui->rendered_revision != ui->model.revision
        || ui->rendered_frames < KEY_STEADY_FRAMES) {
        return;
    }
    step_pressed(ui);
}

/* Gives the key of a step pressed this frame after the frame is laid out, so that the frame, and
   its shot, show the screen the key is pressed on: Dear ImGui takes it with the next frame, and the
   devtools key opens or closes the panel for the next. */
static void give_pressed_key(UiWindow *ui)
{
    if (!ui->pressing) {
        return;
    }
    Step step = next_step(ui->clicks);
    if (step.key != STEP_KEY_NONE) {
        give_key(ui, step_key_code(ui, step), true);
    }
}

/* Takes the next step, pressing its button or key, and lets go the frame after. */
static void take_step(UiWindow *ui)
{
    if (clicks_made(ui)) {
        return;
    }
    ui->since_step++;
    Step step = next_step(ui->clicks);
    if (ui->pressing) {
        if (step.key != STEP_KEY_NONE) {
            give_key(ui, step_key_code(ui, step), false);
        } else {
            simgui_add_mouse_button_event(0, false);
        }
        step_done(ui, step);
    } else if (step.key != STEP_KEY_NONE) {
        press_key(ui, step.key);
    } else {
        press_button(ui, step.intent);
    }
}

void ui_window_shot_name(const UiWindow *ui, char *name, size_t bytes)
{
    const char *stage = UI_STAGE_NAMES[ui->model.stage];
    Step step = clicks_made(ui) ? (Step){} : next_step(ui->clicks);
    if (step.key == STEP_KEY_NONE) {
        snprintf(name, bytes, "%s", stage);
    } else {
        snprintf(name, bytes, "%s-%" PRIu32 "-%.*s", stage, ui->step + 1, (int)step.key_name_length, step.key_name);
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

bool ui_window_open(UiWindow *ui, const Options *options, const MorkSettings *settings)
{
    *ui = (UiWindow){
        .clicks = options->ui_clicks,
        .hold = options->ui_hold_frames,
        .devtools = &settings->devtools,
        .devtools_key = settings->devtools_key,
    };
    if (!clicks_valid(options->ui_clicks)) {
        return false;
    }
    MorkUiSettings mod = {};
    size_t bytecode_bytes = 0;
    char *bytecode = load_mod(options, &mod, &bytecode_bytes);
    if (bytecode == nullptr) {
        return false;
    }
    ui->look = mod.look;
    UiHostConfig config = {
        .script_name = mod.script_name,
        .bytecode = bytecode,
        .bytecode_bytes = bytecode_bytes,
        .translations = settings->translations,
        .script_heap_bytes = mod.script_heap_bytes,
        .script_keeps_bytes = mod.script_keeps_bytes,
        .frame_budget_ns = mod.frame_budget_ns,
        .window_frames = mod.window_frames,
        .load_budget_ns = mod.load_budget_ns,
        .grace_ns = mod.grace_ns,
    };
    /* The host first, then Dear ImGui's heap. */
    size_t host_bytes = ui_host_footprint(&config);
    size_t block_bytes;
    if (host_bytes == 0 || ckd_add(&block_bytes, host_bytes, mod.draw_heap_bytes)) {
        fprintf(stderr, "ui: the UI's block size overflows\n");
        ui_host_free_bytecode(bytecode);
        return false;
    }
    ui->block = block_alloc(block_bytes, UI_HOST_ALIGNMENT);
    if (ui->block == nullptr) {
        fprintf(stderr, "ui: no memory for the UI's block of %zu bytes\n", block_bytes);
        ui_host_free_bytecode(bytecode);
        return false;
    }
    if (!ui_pool_init(&ui->draw_pool, (unsigned char *)ui->block + host_bytes, mod.draw_heap_bytes)) {
        fprintf(stderr, "ui: ui.json's draw heap of %" PRIu64 " KiB is too small for a pool\n",
                mod.draw_heap_bytes >> 10);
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
    /* A failed open closes the block too, but has no frozen bytes to subtract. */
    ui->block_bytes = block_bytes;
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

/* The devtools panel, open with content's tools while the player is in the world, `view` theirs:
   each on while the player moves in its mode, and as the server admits that mode for them. It
   closes as they leave the world. */
static UiDevtools devtools_shown(UiWindow *ui, const MorkView *view)
{
    bool was_open = ui->input.devtools.open;
    devtools_keys_observe(&ui->input.devtools, view != nullptr, view != nullptr ? view->mode_admissions : nullptr);
    if (was_open && !ui->input.devtools.open) {
        printf("ui: devtools panel closed\n");
        fflush(stdout);
    }
    UiDevtools shown = { .open = ui->input.devtools.open };
    if (view == nullptr || !shown.open) {
        return shown;
    }
    shown.tool_count = ui->devtools->tool_count;
    for (uint32_t i = 0; i < shown.tool_count; i++) {
        const MorkDevtool *tool = &ui->devtools->tools[i];
        UiTool *to = &shown.tools[i];
        snprintf(to->id, sizeof to->id, "%s", tool->id);
        snprintf(to->words, sizeof to->words, "%s", tool->words.chars);
        snprintf(to->key, sizeof to->key, "%s", tool->key_name);
        to->on = view->player.mode == tool->mode;
        to->admission = view->mode_admissions[tool->mode];
    }
    return shown;
}

/* The view model of the client as it stands, a new revision whenever it shows something else. */
static void observe(UiWindow *ui, const Visit *visit, const MorkView *view)
{
    UiViewModel now = ui->not_started ? not_started(ui) : visiting(ui, visit);
    now.devtools = devtools_shown(ui, view);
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

bool ui_window_holds_input(const UiWindow *ui)
{
    return ui_input_holds(&ui->input);
}

/* Closes a panel the screen does not show: the UI mod drew no window for the model that opened it,
   or its script is stopped. It would hold the player's input with nothing on screen to say why. */
static void close_unseen_devtools(UiWindow *ui)
{
    bool drawn_for_it = ui->model.devtools.open && ui->rendered_revision == ui->model.revision;
    if (ui->input.devtools.open && (ui->stopped || (drawn_for_it && !ui->rendered.windowed))) {
        ui->input.devtools.open = false;
        printf("ui: the UI shows no devtools panel, so it is closed\n");
        fflush(stdout);
    }
}

static void sync_focus(UiWindow *ui)
{
    UiFocusChange focus = ui_input_sync_focus(&ui->input);
    if (focus != UI_FOCUS_NONE) {
        ui_render_focus(focus == UI_FOCUS_GAINED);
    }
}

bool ui_window_event(UiWindow *ui, const sapp_event *event)
{
    bool is_key = event->type == SAPP_EVENTTYPE_KEY_DOWN || event->type == SAPP_EVENTTYPE_KEY_UP;
    bool pressed = event->type == SAPP_EVENTTYPE_KEY_DOWN && !event->key_repeat;
    bool was_open = ui->input.devtools.open;
    UiInputAction action =
        ui_input_event(&ui->input, ui->devtools, ui->devtools_key, is_key, (uint32_t)event->key_code, pressed);
    if (ui->input.devtools.open != was_open) {
        printf("ui: devtools panel %s\n", ui->input.devtools.open ? "opened" : "closed");
        fflush(stdout);
    }
    if (action.focus != UI_FOCUS_NONE) {
        ui_render_focus(action.focus == UI_FOCUS_GAINED);
    }
    if (action.route == UI_EVENT_PASS) {
        return false;
    }
    if (action.route == UI_EVENT_IMGUI) {
        simgui_handle_event(event);
    }
    return true;
}

UiAsk ui_window_update(UiWindow *ui, MorkCore *core, const Visit *visit, const MorkView *view)
{
    CpuScope scope = cpu_scope_begin();
    observe(ui, visit, view);
    sync_focus(ui);
    ui_host_post(ui->host, &ui->model);
    UiHostView shown = ui_host_view(ui->host);
    for (uint32_t i = 0; core != nullptr && i < shown.frames; i++) {
        report_timing(core, MorkTiming_UiScript, shown.frame_cpu_ns[i]);
    }
    take_step(ui);
    simgui_new_frame(&(simgui_frame_desc_t){
        .width = sapp_width(),
        .height = sapp_height(),
        .delta_time = sapp_frame_duration(),
        .dpi_scale = sapp_dpi_scale(),
    });
    UiHostView drawn = shown;
    drawn.disabled = shown.disabled || ui_input_list_stale(&ui->input, shown.list->devtools_open);
    ui->rendered = ui_render(&drawn, &ui->look);
    ui_input_rendered(&ui->input, shown.list->devtools_open, ui->rendered.interactive);
    ui->rendered_frames = ui->rendered_revision == shown.list->revision ? ui->rendered_frames + 1 : 0;
    ui->rendered_revision = shown.list->revision;
    ui->stopped = shown.disabled;
    close_unseen_devtools(ui);
    give_pressed_key(ui);
    UiAsk asked = devtools_keys_arbitrate(&ui->input.devtools, ui->rendered.asked);
    ui->step_asked |= asked.intent != UI_INTENT_NONE;
    /* Input the UI stops taking mid-press must not stay held for its next screen. */
    sync_focus(ui);
    if (core != nullptr) {
        cpu_scope_end(core, MorkTiming_Ui, scope);
    }
    return asked;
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
