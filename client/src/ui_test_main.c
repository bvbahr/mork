/* The UI host's tests, headless, in every build:
     ui-test <content dir> <crosshair-off dir> <crosshair-shape dir> <window-colours dir>
             <Luau's Compiler/src/Builtins.cpp> <case.luau>...
   - first, that the core carries this test's C API digest;
   - the parts on their own: the pool, the triple buffer, the tree's lowering;
   - the script's environment: no global but `require`, and every built-in the compiler has a fast
     call for refused;
   - the base UI mod at every stage, drawn through Dear ImGui, its buttons clicked;
   - the crosshair drawn from the base look, and from the compiled sets of two mods that change it;
   - the windows' style from the compiled set of a mod that colours every part of a window;
   - each case script, run by the host on its thread under the base limits until it does what
     its `-- expect:` line says (run_case);
   - under ASan, that nothing allocates outside the UI's block once it has started. */

#include <float.h>
#include <stdatomic.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "cimgui.h"
#include "core_digest.h"
#include "mork_core.h"
#include "platform.h"
#include "screen_text.h"
#include "test_check.h"
#include "triple_buffer.h"
#include "ui_host.h"
#include "ui_input.h"
#include "ui_pool.h"
#include "ui_render.h"
#include "ui_script.h"
#include "ui_tree.h"
#include "ui_view_model.h"

#if defined(__SANITIZE_ADDRESS__)
/* The sanitizer runtime's hook on every allocation, which gcc's libasan exports without shipping
   compiler-rt's header for it (sanitizer/allocator_interface.h). */
int __sanitizer_install_malloc_and_free_hooks(void (*malloc_hook)(const volatile void *, size_t),
                                              void (*free_hook)(const volatile void *));
#endif

/* How long a case may take to do what it expects: far past any budget it runs under. */
constexpr uint64_t CASE_CAP_MS = 10000;
/* The lists a case that should draw must build. */
constexpr uint64_t CASE_LISTS = 20;
/* The main thread's frame while a case runs. */
constexpr unsigned FRAME_MS = 2;
/* How long a stop may wait for the script's thread to end: a hang guard, as CASE_CAP_MS is, so a
   thread starved on a loaded host is not taken for one that will not end; the time a stop took is
   printed. */
constexpr uint32_t STOP_WAIT_MS = 10000;
constexpr size_t LINE_BYTES = 512;
constexpr size_t SOURCE_BYTES = (size_t)64 * 1024;
constexpr float SCREEN_WIDTH = 1280.0f;
constexpr float SCREEN_HEIGHT = 720.0f;

/* The base UI mod: its limits, and its script compiled. */
static MorkUiSettings base;
static MorkSettings settings_base;
static char *base_bytecode;
static size_t base_bytecode_bytes;

static bool load_base(const char *content_dir)
{
    static uint8_t script[MORK_UI_SCRIPT_BYTES];
    char why[LINE_BYTES] = "";
    if (!check(mork_core_load_settings(content_dir, &settings_base, why, sizeof why) == MorkResult_Ok,
               "the base settings load from %s: %s", content_dir, why)) {
        return false;
    }
    if (!check(mork_core_load_ui(content_dir, &base, script, sizeof script, why, sizeof why) == MorkResult_Ok,
               "the base UI mod loads from %s: %s", content_dir, why)) {
        return false;
    }
    base_bytecode = ui_host_compile((const char *)script, base.script_bytes, &base_bytecode_bytes);
    return base_bytecode != nullptr;
}

/* --- the parts on their own ------------------------------------------------------------------ */

static void test_block_sizes(void)
{
    check(block_alloc(SIZE_MAX, UI_HOST_ALIGNMENT) == nullptr, "padding cannot wrap a block down to zero");
    UiHostConfig config = { .bytecode_bytes = SIZE_MAX };
    check(ui_host_footprint(&config) == 0, "bytecode cannot wrap the heap offset");
    config = (UiHostConfig){ .script_heap_bytes = SIZE_MAX };
    char why[128] = "";
    check(ui_host_start(nullptr, 0, &config, why, sizeof why) == nullptr && strstr(why, "overflow") != nullptr,
          "placement refuses a wrapped heap end before touching the block");
}

static void test_pool(void)
{
    static unsigned char region[64 * 1024];
    UiPool pool;
    check(!ui_pool_init(&pool, region, 64), "a pool too small for its bookkeeping fails");
    check(ui_pool_init(&pool, region, sizeof region), "a pool starts");
    unsigned char *a = ui_pool_alloc(&pool, 100);
    bool live = a != nullptr && ui_pool_live(&pool) >= 100;
    check(live, "an allocation is counted live");
    if (!live) {
        return;
    }
    memset(a, 7, 100);
    unsigned char *b = ui_pool_realloc(&pool, a, 1000);
    check(b != nullptr && b[0] == 7 && b[99] == 7, "a reallocation keeps what it held");
    check(ui_pool_alloc(&pool, sizeof region) == nullptr, "an allocation past the region fails");
    /* Filled to the last block, the pool still shrinks what it holds. */
    unsigned char *fill[64];
    int filled = 0;
    while (filled < 64 && (fill[filled] = ui_pool_alloc(&pool, 1024)) != nullptr) {
        filled++;
    }
    unsigned char *shrunk = ui_pool_realloc(&pool, b, 10);
    check(shrunk != nullptr && shrunk == b && shrunk[9] == 7, "a shrink in a full pool keeps its block");
    for (int i = 0; i < filled; i++) {
        ui_pool_free(&pool, fill[i]);
    }
    ui_pool_free(&pool, shrunk);
    check(ui_pool_live(&pool) == 0, "freeing everything leaves nothing live");
}

static void test_triple_buffer(void)
{
    int slots[3] = {};
    TripleBuffer buffer;
    triple_buffer_init(&buffer, &slots[0], &slots[1], &slots[2]);
    bool fresh;
    triple_buffer_take(&buffer, &fresh);
    check(!fresh, "nothing is fresh before a publish");
    *(int *)triple_buffer_back(&buffer) = 1;
    triple_buffer_publish(&buffer);
    *(int *)triple_buffer_back(&buffer) = 2;
    triple_buffer_publish(&buffer);
    const int *taken = triple_buffer_take(&buffer, &fresh);
    check(fresh && *taken == 2, "a take gets the newest publish");
    taken = triple_buffer_take(&buffer, &fresh);
    check(!fresh && *taken == 2, "a take with nothing new keeps the last");
}

/* --- a script run on this thread ------------------------------------------------------------- */

/* A script run here has no supervisor, so only scripts that end are run this way. */
static UiScript rig;
static UiDrawList rig_list;
static unsigned char *rig_heap;

static bool rig_start_with_text(const char *bytecode, size_t bytes, const char *translations)
{
    UiScriptConfig config = {
        .name = "case.luau",
        .bytecode = bytecode,
        .bytecode_bytes = bytes,
        .translations = translations,
        .keeps_bytes = base.script_keeps_bytes,
    };
    if (!ui_script_init(&rig, rig_heap, base.script_heap_bytes, &config)) {
        return false;
    }
    ui_script_load(&rig);
    return ui_script_runnable(&rig);
}

static bool rig_start(const char *bytecode, size_t bytes)
{
    return rig_start_with_text(bytecode, bytes, settings_base.translations);
}

static bool rig_frame(const UiViewModel *view)
{
    bool built = ui_script_frame(&rig, view, &rig_list);
    ui_script_end_frame(&rig);
    return built;
}

/* Loads `source` and runs one frame of it on `view`; false when no list was built. */
static bool rig_run(const char *source, const UiViewModel *view)
{
    size_t bytes = 0;
    char *bytecode = ui_host_compile(source, strlen(source), &bytes);
    bool built = rig_start(bytecode, bytes) && rig_frame(view);
    ui_host_free_bytecode(bytecode);
    return built;
}

static const UiViewModel CONNECTING = { .revision = 1, .stage = UI_STAGE_CONNECTING, .address = "127.0.0.1:4000" };

static uint32_t count_ops(const UiDrawList *list, UiDrawOp op)
{
    uint32_t count = 0;
    for (uint32_t i = 0; i < list->cmd_count; i++) {
        count += list->cmds[i].op == op;
    }
    return count;
}

static bool contains(const char *text, size_t length, const char *part)
{
    size_t part_length = strlen(part);
    for (size_t at = 0; at + part_length <= length; at++) {
        if (memcmp(text + at, part, part_length) == 0) {
            return true;
        }
    }
    return false;
}

/* Whether a command's text is `expected`. */
static bool text_is(const UiDrawList *list, const UiDrawCmd *cmd, const char *expected)
{
    size_t length = strlen(expected);
    return cmd->length == length && memcmp(list->text + cmd->text, expected, length) == 0;
}

/* Whether a command of `op` holds text with `part` in it. */
static bool holds(const UiDrawList *list, UiDrawOp op, const char *part)
{
    for (uint32_t i = 0; i < list->cmd_count; i++) {
        const UiDrawCmd *cmd = &list->cmds[i];
        if (cmd->op == op && contains(list->text + cmd->text, cmd->length, part)) {
            return true;
        }
    }
    return false;
}

static void test_tree(void)
{
    check(rig_run("return {ui = function(vm) return {tag = 'window', title = 'Go##x', children = {"
                  "{tag = 'button', id = 'a', label = 'Press##hidden', onClick = {verb = 'retry'}},"
                  "{tag = 'button', id = 'b', label = 'Leave', onClick = {verb = 'quit'}, disabled = true}}} end}",
                  &CONNECTING),
          "a window of buttons builds: %s", ui_script_error(&rig));
    check(holds(&rig_list, UI_DRAW_WINDOW, "Go#x") && holds(&rig_list, UI_DRAW_BUTTON, "Press#hidden")
              && !holds(&rig_list, UI_DRAW_WINDOW, "##") && !holds(&rig_list, UI_DRAW_BUTTON, "##"),
          "titles and labels keep no \"##\", Dear ImGui's id marker");
    const UiDrawCmd *cmds = rig_list.cmds;
    check(rig_list.cmd_count == 4 && cmds[1].intent == UI_INTENT_RETRY && cmds[2].intent == UI_INTENT_QUIT
              && (cmds[2].flags & UI_DRAW_DISABLED),
          "a button's onClick is its intent, and disabled is kept");

    rig_run("return {ui = function(vm) return {tag = 'window', title = 's', children = {"
            "{tag = 'space'}, {tag = 'space', height = 3}}} end}",
            &CONNECTING);
    check(rig_list.cmd_count == 4 && (cmds[1].flags & UI_DRAW_LOOKS_HEIGHT)
              && !(cmds[2].flags & UI_DRAW_LOOKS_HEIGHT) && cmds[2].h == 3.0f,
          "a space without a height takes the look's, and one with a height keeps it");

    rig_run("return {ui = function(vm) return {tag = 'window', title = '\\0visible to Luau only'} end}", &CONNECTING);
    check(holds(&rig_list, UI_DRAW_WINDOW, "(untitled)"), "a title cut to nothing at a NUL is a placeholder");

    rig_run("return {ui = function(vm) return {tag = 'window', title = 'w', children = {"
            "{tag = 'button', id = 'same', label = 'one'}, {tag = 'button', id = 'same', label = 'two'},"
            "{tag = 'button', id = 'c', label = 'x', onClick = {verb = 'format the disk'}},"
            "{tag = 'mystery'}, 42}} end}",
            &CONNECTING);
    check(holds(&rig_list, UI_DRAW_BAD, "another control has this id"), "a second button with an id is a bad node");
    check(holds(&rig_list, UI_DRAW_BAD, "onClick is"), "an onClick of no known verb is a bad node");
    check(holds(&rig_list, UI_DRAW_BAD, "unknown tag"), "an unknown tag is a bad node");
    check(holds(&rig_list, UI_DRAW_BAD, "not a table"), "a child that is not a table is a bad node");

    rig_run("local row: any = {tag = 'row'}\n"
            "row.children = {row, {tag = 'text', text = 'after'}}\n"
            "return {ui = function(vm) return {tag = 'window', title = 'cycle', children = {row}} end}",
            &CONNECTING);
    check(holds(&rig_list, UI_DRAW_BAD, "nested too deep"), "a tree that holds itself stops at the depth limit");

    rig_run("local dag: any = {tag = 'text', text = 'leaf'}\n"
            "for _ = 1, 40 do dag = {tag = 'row', children = {dag, dag}} end\n"
            "return {ui = function(vm) return {tag = 'window', title = 'dag', children = {dag}} end}",
            &CONNECTING);
    check(rig_list.cut == UI_CUT_NODES && count_ops(&rig_list, UI_DRAW_WINDOW_END) == 1,
          "a DAG of 2^40 leaves is cut at the node budget, its window still closed");

    rig_run("local s = 'x' for _ = 1, 15 do s = s .. s end\n"
            "return {ui = function(vm) local t = {} for i = 1, 10 do t[i] = {tag = 'text', text = s} end\n"
            "return {tag = 'window', title = 'long', children = t} end}",
            &CONNECTING);
    check(holds(&rig_list, UI_DRAW_TEXT, "...") && rig_list.text_used <= UI_LIST_MAX_TEXT,
          "long text is cut to fit the list");

    rig_run("return {ui = function(vm) local w = {} for i = 1, 50 do\n"
            "w[i] = {tag = 'window', title = 'w' .. i} end return w end}",
            &CONNECTING);
    check(count_ops(&rig_list, UI_DRAW_WINDOW) == UI_LIST_MAX_WINDOWS && holds(&rig_list, UI_DRAW_BAD, "more windows"),
          "windows past the UI's few are bad nodes");
}

/* Playing with the devtools panel open: content's tools, flight on and admitted, the second denied. */
static const UiViewModel DEVTOOLS_OPEN = {
    .revision = 1,
    .stage = UI_STAGE_PLAYING,
    .address = "127.0.0.1:4000",
    .devtools = {
        .open = true,
        .tool_count = 2,
        .tools = {
            { .id = "flight", .words = "Flight", .key = "F", .on = true, .admission = MorkModeAdmission_Admitted },
            { .id = "hover", .words = "Hover", .key = "H", .admission = MorkModeAdmission_NotGranted },
        },
    },
};

/* A toggle is a control like a button, whose on is kept; a tool's intent names one of the devtools
   the view model lists, by its place among them, and no other. */
static void test_toggle(void)
{
    check(rig_run("return {ui = function(vm) return {tag = 'window', title = 't', children = {"
                  "{tag = 'toggle', id = 'f', label = 'Fly', on = true, onClick = {verb = 'tool', tool = 'hover'}},"
                  "{tag = 'toggle', label = 'Off', disabled = true}}} end}",
                  &DEVTOOLS_OPEN),
          "a window of toggles builds: %s", ui_script_error(&rig));
    const UiDrawCmd *cmds = rig_list.cmds;
    check(rig_list.cmd_count == 4 && cmds[1].op == UI_DRAW_TOGGLE && (cmds[1].flags & UI_DRAW_ON)
              && cmds[1].intent == UI_INTENT_TOOL && cmds[1].tool == 1 && cmds[2].op == UI_DRAW_TOGGLE
              && !(cmds[2].flags & UI_DRAW_ON) && (cmds[2].flags & UI_DRAW_DISABLED),
          "a toggle keeps whether it is on, its tool's place among the devtools and disabled");

    rig_run("return {ui = function(vm) return {tag = 'window', title = 't', children = {"
            "{tag = 'toggle', label = 'a', onClick = {verb = 'tool', tool = 'noclip'}},"
            "{tag = 'toggle', label = 'b', onClick = {verb = 'tool'}},"
            "{tag = 'toggle', id = 'x', label = 'c'}, {tag = 'button', id = 'x', label = 'd'}}} end}",
            &DEVTOOLS_OPEN);
    check(count_ops(&rig_list, UI_DRAW_TOGGLE) == 1 && holds(&rig_list, UI_DRAW_BAD, "with tool = ")
              && holds(&rig_list, UI_DRAW_BAD, "another control has this id"),
          "a tool's intent naming no listed tool, or none, is a bad node, and a toggle's id is a control's");

    rig_run("return {ui = function(vm) return {tag = 'window', title = 't', children = {"
            "{tag = 'toggle', label = 'a', onClick = {verb = 'tool', tool = 'flight'}}}} end}",
            &CONNECTING);
    check(count_ops(&rig_list, UI_DRAW_TOGGLE) == 0 && holds(&rig_list, UI_DRAW_BAD, "with tool = "),
          "with the panel closed no tool is listed, so a tool's intent is a bad node");
}

/* The base mod's panel lists content's tools in content's order and words, each on as the view
   model says, and says why the server denies one, pressed off. */
static void test_base_devtools(void)
{
    if (!check(rig_start(base_bytecode, base_bytecode_bytes) && rig_frame(&DEVTOOLS_OPEN),
               "the base mod shows the devtools panel: %s", ui_script_error(&rig))) {
        return;
    }
    const UiDrawCmd *cmds = rig_list.cmds;
    int first = -1;
    int second = -1;
    for (uint32_t i = 0; i < rig_list.cmd_count; i++) {
        if (cmds[i].op == UI_DRAW_TOGGLE) {
            *(first < 0 ? &first : &second) = (int)i;
        }
    }
    check(first >= 0 && second > first && cmds[first].tool == 0 && cmds[second].tool == 1
              && text_is(&rig_list, &cmds[first], "[F] Flight") && text_is(&rig_list, &cmds[second], "[H] Hover"),
          "the panel has a toggle a tool, in content's order, with each tool's key beside its words");
    check(first >= 0 && second >= 0 && (cmds[first].flags & UI_DRAW_ON) && !(cmds[first].flags & UI_DRAW_DISABLED)
              && !(cmds[second].flags & UI_DRAW_ON) && (cmds[second].flags & UI_DRAW_DISABLED),
          "a tool is on as the player moves in its mode, and pressed off when the server denies it");
    check(holds(&rig_list, UI_DRAW_TEXT, "does not grant"), "the panel says the server does not grant a tool");

    /* The settings pass through the id when a translation is missing, up to MAX_KEY_BYTES. */
    static const char missing[] = "mod:012345678901234567890123456789012345678901234567890123456789";
    static_assert(sizeof missing - 1 == 64);
    UiViewModel untranslated = DEVTOOLS_OPEN;
    untranslated.revision = 2;
    memcpy(untranslated.devtools.tools[0].words, missing, sizeof missing);
    check(rig_frame(&untranslated) && holds(&rig_list, UI_DRAW_TOGGLE, missing),
          "the key prefix leaves room for the entire missing text id");

    UiViewModel closed = DEVTOOLS_OPEN;
    closed.revision = 3;
    closed.devtools = (UiDevtools){};
    check(rig_frame(&closed) && rig_list.cmd_count == 0, "with the panel closed, the base mod shows nothing at play");
}

/* The pane open on three view distances, the last past what memory holds, the second a rejoin's and chosen; two
   coarse options and two fog starts. */
static const UiViewModel VIEW_OPEN = {
    .revision = 1,
    .stage = UI_STAGE_PLAYING,
    .view_settings = {
        .open = true,
        .rejoin_owed = true,
        .distance_count = 3,
        .coarse_count = 2,
        .fog_count = 2,
        .distances = {
            { .metres = { 64, 48 }, .usable = true },
            { .metres = { 96, 64 }, .on = true, .usable = true, .rejoins = true },
            { .metres = { 128, 96 }, .why = MorkViewBound_Memory, .rejoins = true },
        },
        .coarse = { { .metres = { 24, 40 }, .usable = true }, { .metres = { 36, 48 }, .on = true, .usable = true } },
        .fog = { { .metres = { 32 }, .on = true, .usable = true }, { .metres = { 40 }, .usable = true } },
    },
};

/* A "view_settings" intent names a setting and a place, from 1, among the offers the view model lists. */
static void test_view_settings_intent(void)
{
    check(rig_run("return {ui = function(vm) return {tag = 'window', title = 't', children = {"
                  "{tag = 'toggle', label = 'a', onClick = {verb = 'view_settings', setting = 'distance', choice = 2}},"
                  "{tag = 'toggle', label = 'b', onClick = {verb = 'view_settings', setting = 'coarse', choice = 2}},"
                  "{tag = 'toggle', label = 'c', onClick = {verb = 'view_settings', setting = 'fog', choice = 1}}}} end}",
                  &VIEW_OPEN),
          "the pane's intents build: %s", ui_script_error(&rig));
    const UiDrawCmd *cmds = rig_list.cmds;
    check(rig_list.cmd_count == 5 && cmds[1].intent == UI_INTENT_VIEW_SETTINGS
              && cmds[1].setting == MorkViewSetting_Distance && cmds[1].choice == 1
              && cmds[2].setting == MorkViewSetting_Coarse && cmds[2].choice == 1
              && cmds[3].setting == MorkViewSetting_Fog && cmds[3].choice == 0,
          "each names its setting and its offer's place");

    static const char *const BAD[] = {
        "setting = 'distance', choice = 0", "setting = 'distance', choice = 4", "setting = 'fog', choice = 3",
        "setting = 'fog', choice = 1.5",    "setting = 'shadows', choice = 1",  "setting = 'fog'",
        "choice = 1",                       "setting = 1, choice = 1",
    };
    for (size_t i = 0; i < sizeof BAD / sizeof *BAD; i++) {
        char source[256];
        snprintf(source, sizeof source,
                 "return {ui = function(vm) return {tag = 'window', title = 't', children = {"
                 "{tag = 'toggle', label = 'a', onClick = {verb = 'view_settings', %s}}}} end}",
                 BAD[i]);
        rig_run(source, &VIEW_OPEN);
        check(count_ops(&rig_list, UI_DRAW_TOGGLE) == 0 && holds(&rig_list, UI_DRAW_BAD, "choice = <"),
              "an intent with %s is a bad node", BAD[i]);
    }
    rig_run("return {ui = function(vm) return {tag = 'window', title = 't', children = {"
            "{tag = 'toggle', label = 'a', onClick = {verb = 'view_settings', setting = 'fog', choice = 1}}}} end}",
            &CONNECTING);
    check(count_ops(&rig_list, UI_DRAW_TOGGLE) == 0, "with the pane closed no offer is listed");
}

/* The pane's lists are what the core shows of the player's choice. */
static void test_view_settings_model(void)
{
    const MorkViewChoices choices = {
        .distance_count = 2,
        .coarse_count = 2,
        .fog_count = 2,
        .distance = 1,
        .coarse = 1,
        .fog = 0,
        .rejoin_owed = 1,
        .distances = { { .asked = { 64, 48 }, .had = { 64, 48 } },
                       { .asked = { 96, 64 }, .had = { 64, 48 }, .bound = MorkViewBound_Server, .rejoin = 1 } },
        .coarse_beyond = { { 24, 40 }, { 36, 48 } },
        .fog_from_m = { 31.6f, 40.0f },
    };
    UiViewSettings pane = { .open = true };
    ui_view_settings(&pane, &choices);
    check(pane.open && pane.rejoin_owed && pane.distance_count == 2 && pane.coarse_count == 2 && pane.fog_count == 2,
          "the pane lists as many offers as the core");
    const UiViewOffer *near = &pane.distances[0];
    const UiViewOffer *far = &pane.distances[1];
    check(near->metres[0] == 64 && near->metres[1] == 48 && near->usable && !near->on && !near->rejoins
              && far->metres[0] == 96 && far->metres[1] == 64 && !far->usable && far->on && far->rejoins
              && far->why == MorkViewBound_Server,
          "a view distance is named as content asks it, and pressed off by what bounds it");
    check(pane.coarse[0].metres[0] == 24 && pane.coarse[0].metres[1] == 40 && !pane.coarse[0].on && pane.coarse[1].on
              && pane.fog[0].metres[0] == 32 && pane.fog[0].on && pane.fog[1].metres[0] == 40 && !pane.fog[1].on,
          "coarse steps and fog are named in metres, the fog's rounded, the choice on");

    UiViewModel a = { .view_settings = pane };
    check(ui_view_model_same(&a, &a), "a model is the same as itself");
    UiViewModel b = a;
    b.view_settings.distances[0].on = true;
    check(!ui_view_model_same(&a, &b), "another choice shows otherwise");
    b = a;
    b.view_settings.fog[1].metres[0] = 41;
    check(!ui_view_model_same(&a, &b), "as does another distance of the fog");
    b = a;
    b.view_settings.rejoin_owed = false;
    check(!ui_view_model_same(&a, &b), "as does a rejoin no longer owed");
    b = a;
    b.rejoining = true;
    check(!ui_view_model_same(&a, &b), "as does a rejoin under way");
    b = a;
    b.settings_trouble = UI_SETTINGS_UNWRITTEN;
    check(!ui_view_model_same(&a, &b), "as does a trouble of the file");
}

/* A trouble of the view settings file is told while a session is held, for a while from when it was met or the
   session opened, whichever is later, and then no more. */
static void test_view_settings_notice(void)
{
    Visit visit = { .stage = VISIT_CONNECT, .opened_ms = 0 };
    UiViewModel joining = {};
    check(ui_view_settings_notice(&joining, &visit, UI_SETTINGS_UNREAD, "why", 100, 5000, 500)
              && joining.settings_trouble == UI_SETTINGS_KEPT,
          "it waits for the session");
    visit = (Visit){ .stage = VISIT_LISTEN, .opened_ms = 1000 };
    UiViewModel opened = {};
    check(ui_view_settings_notice(&opened, &visit, UI_SETTINGS_UNREAD, "why", 100, 1499, 500)
              && opened.settings_trouble == UI_SETTINGS_UNREAD && strcmp(opened.settings_why, "why") == 0,
          "one met before the session is told from the session's opening");
    UiViewModel past = {};
    check(!ui_view_settings_notice(&past, &visit, UI_SETTINGS_UNREAD, "why", 100, 1500, 500)
              && past.settings_trouble == UI_SETTINGS_KEPT,
          "and no longer");
    UiViewModel later = {};
    check(ui_view_settings_notice(&later, &visit, UI_SETTINGS_UNWRITTEN, "why", 3000, 3499, 500)
              && later.settings_trouble == UI_SETTINGS_UNWRITTEN,
          "one met in the session is told from when it was met");
    UiViewModel nothing = {};
    check(ui_view_settings_notice(&nothing, &visit, UI_SETTINGS_KEPT, "", 0, 9000, 500)
              && nothing.settings_trouble == UI_SETTINGS_KEPT,
          "with no trouble there is nothing to tell");
}

/* --- the environment ------------------------------------------------------------------------- */

/* Globals a script of Luau's standard environment would find. */
static const char *const LIBRARY_GLOBALS[] = {
    "_G",     "_VERSION",   "assert",   "bit32",    "buffer",  "collectgarbage", "coroutine", "debug",
    "error",  "gcinfo",     "getfenv",  "getmetatable", "io",  "ipairs",         "load",      "loadstring",
    "math",   "newproxy",   "next",     "os",       "pairs",   "pcall",          "print",     "rawequal",
    "rawget", "rawlen",     "rawset",   "select",   "setfenv", "setmetatable",   "string",    "table",
    "tonumber", "tostring", "type",     "typeof",   "unpack",  "utf8",           "vector",    "xpcall",
};

static void test_globals(void)
{
    for (size_t i = 0; i < sizeof LIBRARY_GLOBALS / sizeof LIBRARY_GLOBALS[0]; i++) {
        char source[LINE_BYTES];
        snprintf(source, sizeof source,
                 "local found = %s ~= nil\n"
                 "return {ui = function(vm) return if found then {tag = 'window', title = 'leak'} else false end}",
                 LIBRARY_GLOBALS[i]);
        check(rig_run(source, &CONNECTING) && rig_list.cmd_count == 0, "the global %s is in the script's environment",
              LIBRARY_GLOBALS[i]);
    }
    check(rig_run("local t = require('@mork/types') local n = 0 for _ in t do n += 1 end\n"
                  "return {ui = function(vm) return if n == 0 then false else {tag = 'separator'} end}",
                  &CONNECTING)
              && rig_list.cmd_count == 0,
          "require gives back an empty table: %s", ui_script_error(&rig));
    check(!rig_run("return {ui = function(vm) return {tag = 'window', title = ('x'):rep(3)} end}", &CONNECTING)
              && strstr(ui_script_error(&rig), "attempt to index string") != nullptr,
          "a string has no methods: %s", ui_script_error(&rig));
    check(!rig_run("return {ui = function(vm) vm.stage = 'playing' return false end}", &CONNECTING),
          "the view model is read-only");
    check(!rig_run("_G = 1 return {ui = function(vm) return false end}", &CONNECTING),
          "the globals are read-only");
}

/* The text between `marker` and the next quote on `line`, into `out`; false when there is none. */
static bool quoted_after(const char *line, const char *marker, char *out, size_t out_bytes)
{
    const char *at = strstr(line, marker);
    if (at == nullptr) {
        return false;
    }
    at += strlen(marker);
    size_t length = strcspn(at, "\"");
    if (at[length] != '"' || length + 1 > out_bytes) {
        return false;
    }
    memcpy(out, at, length);
    out[length] = '\0';
    return true;
}

/* Every built-in Luau's compiler turns into a fast call, as its source names them, must fail to
   call: the VM runs a fast call only in an environment marked safe, which the script's is not. */
static void test_builtins(const char *builtins_path)
{
    FILE *file = open_file(builtins_path, "r");
    check(file != nullptr, "Luau's built-ins at %s can be read", builtins_path);
    if (file == nullptr) {
        return;
    }
    char line[LINE_BYTES];
    char object[64] = "";
    int refused = 0;
    while (fgets(line, sizeof line, file) != nullptr) {
        char name[160];
        char part[64];
        /* The error a call of the built-in must end in: its library, or itself, is nil. */
        char wanted[160];
        if (quoted_after(line, "builtin.object == \"", part, sizeof part)) {
            snprintf(object, sizeof object, "%s", part);
        }
        if (quoted_after(line, "builtin.method == \"", part, sizeof part)) {
            snprintf(name, sizeof name, "%s.%s", object, part);
            snprintf(wanted, sizeof wanted, "attempt to index nil with '%s'", part);
        } else if (quoted_after(line, "builtin.isGlobal(\"", name, sizeof name)) {
            snprintf(wanted, sizeof wanted, "attempt to call a nil value");
        } else {
            continue;
        }
        char source[LINE_BYTES];
        snprintf(source, sizeof source,
                 "return {ui = function(vm) local reached = %s(1, 2, 3)\n"
                 "return {tag = 'window', title = 'reached'} end}",
                 name);
        bool failed = !rig_run(source, &CONNECTING);
        if (check(failed && strstr(ui_script_error(&rig), wanted) != nullptr,
                  "the built-in %s is not nil to the script: %s", name, failed ? ui_script_error(&rig) : "it ran")) {
            refused++;
        }
    }
    fclose(file);
    check(refused > 50, "Luau's source names its built-ins (%d found)", refused);
    printf("builtins: %d refused\n", refused);
}

/* --- the types the scripts are checked against ----------------------------------------------- */

/* How many times `prefix` followed by `name` and a closing quote stands in `span`. */
static int named_in(const char *span, size_t span_length, const char *prefix, const char *name)
{
    char quoted[96];
    snprintf(quoted, sizeof quoted, "%s%s\"", prefix, name);
    size_t length = strlen(quoted);
    int found = 0;
    for (size_t at = 0; at + length <= span_length; at++) {
        found += memcmp(span + at, quoted, length) == 0;
    }
    return found;
}

/* How many names `prefix` introduces in `span`: a name is lower-case letters, dashes and underscores, then a
   closing quote. */
static int names_after(const char *span, size_t span_length, const char *prefix)
{
    size_t prefix_length = strlen(prefix);
    int found = 0;
    for (size_t at = 0; at + prefix_length <= span_length; at++) {
        if (memcmp(span + at, prefix, prefix_length) != 0) {
            continue;
        }
        size_t end = at + prefix_length;
        while (end < span_length && ((span[end] >= 'a' && span[end] <= 'z') || span[end] == '-' || span[end] == '_')) {
            end++;
        }
        found += end > at + prefix_length && end < span_length && span[end] == '"';
    }
    return found;
}

/* The text from `start` to `end` in `text`, its length written to `length`; nullptr without them. */
static const char *span_of(const char *text, const char *start, const char *end, size_t *length)
{
    const char *from = strstr(text, start);
    const char *to = from != nullptr ? strstr(from, end) : nullptr;
    if (to == nullptr) {
        return nullptr;
    }
    *length = (size_t)(to - from);
    return from;
}

/* `names` and the names `prefix` introduces in the span are one set. */
static void check_names(const char *types, const char *start, const char *end, const char *prefix,
                        const char *const *names, int count)
{
    size_t length = 0;
    const char *span = span_of(types, start, end, &length);
    if (!check(span != nullptr, "types.luau has %s", start)) {
        return;
    }
    int listed = 0;
    for (int i = 0; i < count; i++) {
        if (names[i] == nullptr) {
            continue;
        }
        listed++;
        check(named_in(span, length, prefix, names[i]) == 1, "types.luau's %s names %s once", start, names[i]);
    }
    /* Every name the span gives is one of the client's: as many as the client has. */
    int given = names_after(span, length, prefix);
    check(given == listed, "types.luau's %s names %d, the client %d", start, given, listed);
}

/* content/ui/types.luau restates the client's names for scripts to be checked against: the
   stages, declines, start failures, verbs and tags must be the client's, no more and no fewer. */
static void test_types(const char *content_dir)
{
    char path[LINE_BYTES];
    snprintf(path, sizeof path, "%s/ui/types.luau", content_dir);
    static char types[64 * 1024];
    FILE *file = open_file(path, "rb");
    size_t bytes = file != nullptr ? fread(types, 1, sizeof types - 1, file) : 0;
    if (file != nullptr) {
        fclose(file);
    }
    if (!check(bytes > 0 && bytes < sizeof types - 1, "the UI's types can be read from %s", path)) {
        return;
    }
    types[bytes] = '\0';
    check_names(types, "export type Stage =", "\n", "\"", UI_STAGE_NAMES, UI_STAGES);
    check_names(types, "export type Decline =", "\n", "\"", UI_DECLINE_NAMES, MORK_DECLINE_TEXTS);
    check_names(types, "export type StartFailure =", "\n", "\"", UI_START_FAILURE_NAMES, MORK_START_FAILURE_TEXTS);
    check_names(types, "export type Denial =", "\n", "\"", UI_DENIAL_NAMES, MORK_MODE_ADMISSIONS);
    check_names(types, "export type Intent =", "\n", "verb: \"", UI_INTENT_VERBS, UI_INTENTS);
    check_names(types, "export type Node =", "\n\n", "tag: \"", UI_NODE_TAGS, UI_NODE_KINDS);
}

/* --- Dear ImGui, drawing to nothing ---------------------------------------------------------- */

static UiPool draw_pool;
static void *draw_heap;

/* A context drawing in a draw heap of `heap_bytes`, its text `text_px` high. */
static bool imgui_open(size_t heap_bytes, float text_px)
{
    draw_heap = block_alloc(heap_bytes, 64);
    if (!check(draw_heap != nullptr && ui_pool_init(&draw_pool, draw_heap, heap_bytes), "a draw heap")) {
        return false;
    }
    ui_render_allocate_from(&draw_pool);
    igCreateContext(nullptr);
    ImGuiIO *io = igGetIO();
    io->DisplaySize = (ImVec2){ SCREEN_WIDTH, SCREEN_HEIGHT };
    io->DeltaTime = 1.0f / 60.0f;
    /* The font's textures are taken as a renderer takes them (imgui_take_textures), which sokol_imgui
       says before the font is configured. */
    io->BackendFlags |= ImGuiBackendFlags_RendererHasTextures;
    MorkUiLook look = base.look;
    look.text = text_px;
    return check(ui_render_configure(&look), "the client's font loads at %.0f px", (double)text_px);
}

static void imgui_close(void)
{
    igDestroyContext(nullptr);
    block_free(draw_heap);
    draw_heap = nullptr;
}

/* What sokol_imgui does with the font's textures after a frame, with no GPU: each made or updated
   is taken, and each Dear ImGui no longer uses is let go, so that the draw heap holds what it
   holds in the client. Each texture made or updated is counted. */
static unsigned texture_changes;

static void imgui_take_textures(void)
{
    ImVector_ImTextureDataPtr *textures = &igGetPlatformIO()->Textures;
    for (int i = 0; i < textures->Size; i++) {
        ImTextureData *texture = textures->Data[i];
        if (texture->Status == ImTextureStatus_WantCreate) {
            texture_changes++;
            ImTextureData_SetTexID(texture, (ImTextureID)i + 1);
            ImTextureData_SetStatus(texture, ImTextureStatus_OK);
        } else if (texture->Status == ImTextureStatus_WantUpdates) {
            texture_changes++;
            ImTextureData_SetStatus(texture, ImTextureStatus_OK);
        } else if (texture->Status == ImTextureStatus_WantDestroy && texture->UnusedFrames > 0) {
            ImTextureData_SetTexID(texture, ImTextureID_Invalid);
            ImTextureData_SetStatus(texture, ImTextureStatus_Destroyed);
        }
    }
}

static UiRendered imgui_frame(const UiHostView *view)
{
    igNewFrame();
    UiRendered rendered = ui_render(view, &base.look);
    igRender();
    imgui_take_textures();
    return rendered;
}

/* A frame of `text` alone, as the window's own line of text. */
static void imgui_text_frame(const char *text)
{
    igNewFrame();
    ScreenText line = screen_text_begin(&base.look);
    screen_text_line(&line, "%s", text);
    igRender();
    imgui_take_textures();
}

/* A line of the window's own text is drawn over the look's line backing, a rectangle laid down
   before its glyphs, and the windows over the same colour at their own opacity. */
static void test_screen_text_backing(void)
{
    const float *line = base.look.line_backing;
    const float *window = base.look.window_backing;
    ImVec4 window_bg = igGetStyle()->Colors[ImGuiCol_WindowBg];
    check(window_bg.x == window[0] && window_bg.y == window[1] && window_bg.z == window[2] && window_bg.w == window[3],
          "the windows' background is the look's window backing");
    check(line[0] == window[0] && line[1] == window[1] && line[2] == window[2],
          "a line's backing and a window's are one colour");
    igNewFrame();
    const ImVector_ImDrawVert *vertices = &igGetBackgroundDrawList()->VtxBuffer;
    int before = vertices->Size;
    ScreenText text = screen_text_begin(&base.look);
    screen_text_line(&text, "%s", "ab");
    /* The backing is laid down first: a rectangle in the line backing, and the fringe Dear ImGui
       anti-aliases it with, in its colour at no opacity. The glyphs follow, in the text's colour. */
    ImU32 backed = igColorConvertFloat4ToU32((ImVec4){ line[0], line[1], line[2], line[3] });
    const float *colour = base.look.line_colour;
    ImU32 lettered = igColorConvertFloat4ToU32((ImVec4){ colour[0], colour[1], colour[2], 1.0f });
    int i = before;
    int solid = 0;
    for (; i < vertices->Size && (vertices->Data[i].col & ~IM_COL32_A_MASK) == (backed & ~IM_COL32_A_MASK); i++) {
        solid += vertices->Data[i].col == backed;
    }
    check(solid == 4, "a line's backing is a rectangle in the look's line backing, laid down first: %d vertices",
          solid);
    int glyphs = 0;
    for (int after = i; after < vertices->Size; after++) {
        glyphs += vertices->Data[after].col == lettered;
    }
    check(glyphs > 0 && glyphs == vertices->Size - i,
          "a line's glyphs follow its backing: %d of %d vertices in the look's line colour", glyphs,
          vertices->Size - i);
    igRender();
    imgui_take_textures();
}

/* The look of the compiled set in `content_dir`, as the client loads it. */
static bool load_look(const char *content_dir, MorkUiLook *look)
{
    static MorkUiSettings settings;
    static uint8_t script[MORK_UI_SCRIPT_BYTES];
    char why[LINE_BYTES] = "";
    if (!check(mork_core_load_ui(content_dir, &settings, script, sizeof script, why, sizeof why) == MorkResult_Ok,
               "the UI content loads from %s: %s", content_dir, why)) {
        return false;
    }
    *look = settings.look;
    return true;
}

/* The vertices `look`'s crosshair adds to the screen on a frame of its own, aimed or not; how many
   of them are in its colour for that. */
static int crosshair_vertices(const MorkUiLook *look, bool aimed, int *coloured)
{
    igNewFrame();
    const ImVector_ImDrawVert *vertices = &igGetBackgroundDrawList()->VtxBuffer;
    int before = vertices->Size;
    screen_text_crosshair(look, aimed);
    const float *colour = aimed ? look->crosshair.aimed : look->crosshair.unaimed;
    ImU32 packed = igColorConvertFloat4ToU32((ImVec4){ colour[0], colour[1], colour[2], 1.0f });
    *coloured = 0;
    for (int i = before; i < vertices->Size; i++) {
        *coloured += vertices->Data[i].col == packed;
    }
    int added = vertices->Size - before;
    igRender();
    imgui_take_textures();
    return added;
}

/* The vertices a glyph that draws a quad for each character but a space takes. */
static int glyph_vertices(const char *glyph)
{
    int quads = 0;
    for (const char *c = glyph; *c != '\0'; c++) {
        quads += *c != ' ';
    }
    return 4 * quads;
}

/* A mod turns the crosshair off or changes its shape and colours by the look alone: the crosshair
   the client draws is the one the compiled set says, a quad a character in its colour, or nothing. */
static void test_crosshair(const char *off_dir, const char *shape_dir)
{
    MorkUiLook off;
    MorkUiLook shape;
    if (!load_look(off_dir, &off) || !load_look(shape_dir, &shape)) {
        return;
    }
    const struct {
        const char *name;
        const MorkUiLook *look;
    } looks[] = { { "the base", &base.look }, { "the shape mod's", &shape } };
    for (size_t i = 0; i < sizeof looks / sizeof looks[0]; i++) {
        const MorkUiLook *look = looks[i].look;
        for (int aimed = 0; aimed < 2; aimed++) {
            int coloured = 0;
            int drawn = crosshair_vertices(look, aimed, &coloured);
            int wanted = glyph_vertices(look->crosshair.glyph);
            check(look->crosshair.shown && drawn == wanted && coloured == drawn,
                  "%s crosshair \"%s\" is drawn %s, a quad a character in its colour: %d vertices, %d coloured, of %d",
                  looks[i].name, look->crosshair.glyph, aimed ? "aimed" : "unaimed", drawn, coloured, wanted);
        }
    }
    check(strcmp(shape.crosshair.glyph, base.look.crosshair.glyph) != 0
              && glyph_vertices(shape.crosshair.glyph) != glyph_vertices(base.look.crosshair.glyph),
          "the shape mod's crosshair \"%s\" has another shape than the base's \"%s\"", shape.crosshair.glyph,
          base.look.crosshair.glyph);
    int coloured = 0;
    check(!off.crosshair.shown && crosshair_vertices(&off, true, &coloured) == 0
              && crosshair_vertices(&off, false, &coloured) == 0,
          "the off mod's crosshair is not drawn, aimed or not");
}

static ImVec4 style_colour_of(const float colour[4])
{
    return (ImVec4){ colour[0], colour[1], colour[2], colour[3] };
}

/* A part of a window as the look names it, and the style colour Dear ImGui draws it in. */
typedef struct WindowPart {
    const char *name;
    ImGuiCol slot;
    size_t offset;
} WindowPart;

#define WINDOW_PART(field, imgui_slot) { #field, imgui_slot, offsetof(MorkWindowColours, field) }
static const WindowPart WINDOW_PARTS[] = {
    WINDOW_PART(text, ImGuiCol_Text),
    WINDOW_PART(border, ImGuiCol_Border),
    WINDOW_PART(separator, ImGuiCol_Separator),
    WINDOW_PART(title_bar, ImGuiCol_TitleBg),
    WINDOW_PART(title_bar_focused, ImGuiCol_TitleBgActive),
    WINDOW_PART(button, ImGuiCol_Button),
    WINDOW_PART(button_hovered, ImGuiCol_ButtonHovered),
    WINDOW_PART(button_pressed, ImGuiCol_ButtonActive),
    WINDOW_PART(resize_grip, ImGuiCol_ResizeGrip),
    WINDOW_PART(resize_grip_hovered, ImGuiCol_ResizeGripHovered),
    WINDOW_PART(resize_grip_pressed, ImGuiCol_ResizeGripActive),
    WINDOW_PART(resize_edge_hovered, ImGuiCol_SeparatorHovered),
    WINDOW_PART(resize_edge_pressed, ImGuiCol_SeparatorActive),
    WINDOW_PART(scrollbar, ImGuiCol_ScrollbarBg),
    WINDOW_PART(scrollbar_grab, ImGuiCol_ScrollbarGrab),
    WINDOW_PART(scrollbar_grab_hovered, ImGuiCol_ScrollbarGrabHovered),
    WINDOW_PART(scrollbar_grab_pressed, ImGuiCol_ScrollbarGrabActive),
    WINDOW_PART(toggle, ImGuiCol_FrameBg),
    WINDOW_PART(toggle_hovered, ImGuiCol_FrameBgHovered),
    WINDOW_PART(toggle_pressed, ImGuiCol_FrameBgActive),
    WINDOW_PART(toggle_mark, ImGuiCol_CheckMark),
    WINDOW_PART(keyboard_cursor, ImGuiCol_NavCursor),
};
#undef WINDOW_PART
constexpr size_t WINDOW_PART_COUNT = sizeof WINDOW_PARTS / sizeof WINDOW_PARTS[0];
static_assert(WINDOW_PART_COUNT * sizeof(float[4]) == sizeof(MorkWindowColours), "every part of a window is listed");

static const float *part_colour(const MorkUiLook *look, const WindowPart *part)
{
    return (const float *)((const char *)&look->window_colours + part->offset);
}

static bool same_colour(const float a[4], ImVec4 b)
{
    return a[0] == b.x && a[1] == b.y && a[2] == b.z && a[3] == b.w;
}

/* The window the edge test drags, and where its right edge is. */
constexpr float EDGE_WINDOW_AT = 100.0f;
constexpr float EDGE_WINDOW_SIDE = 300.0f;
/* Frames enough for Dear ImGui to show a hovered edge, which it does after 0.04 s. */
constexpr int EDGE_FRAMES = 8;

/* One frame of a sized window with the mouse at its right edge, pressed or not: whether the
   window's drawing holds `colour`. */
static bool edge_frame(bool pressed, const float colour[4])
{
    ImGuiIO *io = igGetIO();
    ImGuiIO_AddMousePosEvent(io, EDGE_WINDOW_AT + EDGE_WINDOW_SIDE, EDGE_WINDOW_AT + EDGE_WINDOW_SIDE * 0.5f);
    ImGuiIO_AddMouseButtonEvent(io, 0, pressed);
    igNewFrame();
    igSetNextWindowPosEx((ImVec2){ EDGE_WINDOW_AT, EDGE_WINDOW_AT }, ImGuiCond_Always, (ImVec2){});
    igSetNextWindowSize((ImVec2){ EDGE_WINDOW_SIDE, EDGE_WINDOW_SIDE }, ImGuiCond_Always);
    igBegin("edge###edge-test", nullptr, ImGuiWindowFlags_NoCollapse | ImGuiWindowFlags_NoSavedSettings);
    ImU32 wanted = igColorConvertFloat4ToU32(style_colour_of(colour));
    const ImVector_ImDrawVert *vertices = &igGetWindowDrawList()->VtxBuffer;
    bool found = false;
    for (int i = 0; i < vertices->Size && !found; i++) {
        found = vertices->Data[i].col == wanted;
    }
    igEnd();
    igRender();
    imgui_take_textures();
    return found;
}

/* A mod that colours every part of a window, none as the base does, reaches every style colour
   the windows draw with: each slot holds the mod's colour once its look is the style, and a
   window's edge is drawn in the mod's resize edge colours while hovered and while dragged. */
static void test_window_colours(const char *mod_dir)
{
    MorkUiLook mod;
    if (!load_look(mod_dir, &mod)) {
        return;
    }
    for (size_t i = 0; i < WINDOW_PART_COUNT; i++) {
        const float *ours = part_colour(&mod, &WINDOW_PARTS[i]);
        check(!same_colour(ours, style_colour_of(part_colour(&base.look, &WINDOW_PARTS[i]))),
              "the window colours mod gives the %s a colour of its own", WINDOW_PARTS[i].name);
    }
    ui_render_style(&mod);
    ImGuiStyle *style = igGetStyle();
    for (size_t i = 0; i < WINDOW_PART_COUNT; i++) {
        check(same_colour(part_colour(&mod, &WINDOW_PARTS[i]), style->Colors[WINDOW_PARTS[i].slot]),
              "the mod's %s colour is the style's", WINDOW_PARTS[i].name);
    }
    check(same_colour(mod.window_backing, style->Colors[ImGuiCol_WindowBg]), "the mod's backing is the style's");
    check(style->DisabledAlpha == mod.disabled_opacity && mod.disabled_opacity != base.look.disabled_opacity,
          "the mod's disabled opacity is the style's");
    const float *hovered = mod.window_colours.resize_edge_hovered;
    const float *pressed = mod.window_colours.resize_edge_pressed;
    bool hover_drawn = false;
    for (int frame = 0; frame < EDGE_FRAMES; frame++) {
        hover_drawn = edge_frame(false, hovered);
    }
    check(hover_drawn, "a window's edge under the pointer is drawn in the mod's resize edge hovered colour");
    bool press_drawn = false;
    for (int frame = 0; frame < EDGE_FRAMES; frame++) {
        press_drawn = edge_frame(true, pressed);
    }
    check(press_drawn, "a window's edge held down is drawn in the mod's resize edge pressed colour");
    /* The mouse is let go away from any window, and the base look is the style again. */
    ImGuiIO *io = igGetIO();
    ImGuiIO_AddMouseButtonEvent(io, 0, false);
    ImGuiIO_AddMousePosEvent(io, -FLT_MAX, -FLT_MAX);
    igNewFrame();
    igRender();
    imgui_take_textures();
    ui_render_style(&base.look);
}

/* Presses the button of `intent` the way the player's mouse would; what the frames asked for. */
static UiIntent imgui_click(const UiHostView *view, UiIntent intent)
{
    UiRendered rendered = imgui_frame(view);
    if (!rendered.pressable[intent]) {
        return UI_INTENT_NONE;
    }
    ImGuiIO *io = igGetIO();
    ImGuiIO_AddMousePosEvent(io, rendered.at[intent][0], rendered.at[intent][1]);
    ImGuiIO_AddMouseButtonEvent(io, 0, true);
    ImGuiIO_AddMouseButtonEvent(io, 0, false);
    UiIntent asked = UI_INTENT_NONE;
    /* Dear ImGui takes one change of a button a frame. */
    for (int frame = 0; frame < 4; frame++) {
        UiIntent this_frame = imgui_frame(view).asked.intent;
        asked = this_frame != UI_INTENT_NONE ? this_frame : asked;
    }
    ImGuiIO_AddMousePosEvent(io, -1.0f, -1.0f);
    return asked;
}

/* Presses `key` the way the player's keyboard would, and lets it go the frame after; what the frames
   asked for. */
static UiAsk imgui_key(const UiHostView *view, ImGuiKey key)
{
    ImGuiIO *io = igGetIO();
    ImGuiIO_AddKeyEvent(io, key, true);
    UiAsk asked = {};
    for (int frame = 0; frame < 4; frame++) {
        if (frame == 1) {
            ImGuiIO_AddKeyEvent(io, key, false);
        }
        UiAsk this_frame = imgui_frame(view).asked;
        asked = this_frame.intent != UI_INTENT_NONE ? this_frame : asked;
    }
    return asked;
}

/* The base mod's panel is the keyboard's: it takes the input as it opens, Down comes to its first
   tool, and Space presses it, asking for that tool. */
static void test_devtools_panel_keys(void)
{
    if (!check(rig_start(base_bytecode, base_bytecode_bytes) && rig_frame(&DEVTOOLS_OPEN),
               "the base mod shows the devtools panel: %s", ui_script_error(&rig))) {
        return;
    }
    UiHostView drawn = { .list = &rig_list, .error = "" };
    bool interactive = false;
    for (int frame = 0; frame < 3; frame++) {
        interactive = imgui_frame(&drawn).interactive;
    }
    check(interactive, "the devtools panel takes the player's input");
    UiAsk moved = imgui_key(&drawn, ImGuiKey_DownArrow);
    UiAsk pressed = imgui_key(&drawn, ImGuiKey_Space);
    check(moved.intent == UI_INTENT_NONE && pressed.intent == UI_INTENT_TOOL && pressed.tool == 0,
          "Down and Space press the panel's first tool: intent %d, tool %u", (int)pressed.intent,
          (unsigned)pressed.tool);
}

static const char VIEW_WORDS[] = "mork.ui:view_offer\0{} x {} m\0mork.ui:view_offer_rejoin\0{} x {} m *\0"
                                 "mork.ui:coarse_offer\0{} / {} m\0mork.ui:fog_offer\0{} m\0"
                                 "mork.ui:view_denied_memory\0{} x {} m: no memory\0"
                                 "mork.ui:settings_unread\0not read: {}\0";

/* The base mod's pane has a toggle an offer, in content's order, each in its words, on for the player's choice,
   pressed off with the reason when it cannot be had, and marked when it takes a rejoin; the keys reach and press
   them. */
static void test_base_view_settings(void)
{
    if (!check(rig_start_with_text(base_bytecode, base_bytecode_bytes, VIEW_WORDS) && rig_frame(&VIEW_OPEN),
               "the base mod shows the view settings pane: %s", ui_script_error(&rig))) {
        return;
    }
    static const struct {
        const char *label;
        uint8_t setting, choice;
        uint8_t flags;
    } WANT[] = {
        { "64 x 48 m", MorkViewSetting_Distance, 0, 0 },
        { "96 x 64 m *", MorkViewSetting_Distance, 1, UI_DRAW_ON },
        { "128 x 96 m *", MorkViewSetting_Distance, 2, UI_DRAW_DISABLED },
        { "24 / 40 m", MorkViewSetting_Coarse, 0, 0 },
        { "36 / 48 m", MorkViewSetting_Coarse, 1, UI_DRAW_ON },
        { "32 m", MorkViewSetting_Fog, 0, UI_DRAW_ON },
        { "40 m", MorkViewSetting_Fog, 1, 0 },
    };
    size_t found = 0;
    for (uint32_t i = 0; i < rig_list.cmd_count; i++) {
        const UiDrawCmd *cmd = &rig_list.cmds[i];
        if (cmd->op != UI_DRAW_TOGGLE) {
            continue;
        }
        if (found < sizeof WANT / sizeof *WANT) {
            check(text_is(&rig_list, cmd, WANT[found].label) && cmd->intent == UI_INTENT_VIEW_SETTINGS
                      && cmd->setting == WANT[found].setting && cmd->choice == WANT[found].choice
                      && (cmd->flags & (UI_DRAW_ON | UI_DRAW_DISABLED)) == WANT[found].flags,
                  "the pane's toggle %zu is %s", found, WANT[found].label);
        }
        found++;
    }
    check(found == sizeof WANT / sizeof *WANT, "the pane has a toggle an offer: %zu", found);
    check(holds(&rig_list, UI_DRAW_TEXT, "128 x 96 m: no memory")
              && holds(&rig_list, UI_DRAW_TEXT, "mork.ui:view_rejoin_mark")
              && holds(&rig_list, UI_DRAW_TEXT, "mork.ui:view_rejoin_owed"),
          "it says why an offer cannot be had, what the mark means and that closing rejoins");

    UiHostView drawn = { .list = &rig_list, .error = "" };
    bool interactive = false;
    for (int frame = 0; frame < 3; frame++) {
        interactive = imgui_frame(&drawn).interactive;
    }
    check(interactive, "the pane takes the player's input");
    /* Tab steps through the toggles in their order, passing the one pressed off, so each row is reached. */
    static const struct {
        int tabs;
        uint8_t setting, choice;
    } PRESSES[] = {
        { 2, MorkViewSetting_Distance, 1 },
        { 2, MorkViewSetting_Coarse, 1 },
        { 2, MorkViewSetting_Fog, 1 },
    };
    for (size_t i = 0; i < sizeof PRESSES / sizeof *PRESSES; i++) {
        for (int tab = 0; tab < PRESSES[i].tabs; tab++) {
            imgui_key(&drawn, ImGuiKey_Tab);
        }
        UiAsk pressed = imgui_key(&drawn, ImGuiKey_Space);
        check(pressed.intent == UI_INTENT_VIEW_SETTINGS && pressed.setting == PRESSES[i].setting
                  && pressed.choice == PRESSES[i].choice,
              "Tab and Space press the pane's toggle %zu: intent %d, setting %u, choice %u", i, (int)pressed.intent,
              (unsigned)pressed.setting, (unsigned)pressed.choice);
    }

    UiViewModel settled = VIEW_OPEN;
    settled.revision = 2;
    settled.view_settings.rejoin_owed = false;
    settled.view_settings.distances[1].rejoins = false;
    settled.view_settings.distances[2].rejoins = false;
    check(rig_frame(&settled) && !holds(&rig_list, UI_DRAW_TEXT, "mork.ui:view_rejoin_mark")
              && !holds(&rig_list, UI_DRAW_TEXT, "mork.ui:view_rejoin_owed")
              && holds(&rig_list, UI_DRAW_TOGGLE, "96 x 64 m"),
          "with nothing past the session no offer is marked and no rejoin told");

    UiViewModel told = { .revision = 3, .stage = UI_STAGE_PLAYING, .settings_trouble = UI_SETTINGS_UNREAD,
                         .settings_why = "view_settings: line 1" };
    check(rig_frame(&told) && holds(&rig_list, UI_DRAW_TEXT, "not read: view_settings: line 1")
              && count_ops(&rig_list, UI_DRAW_TOGGLE) == 0,
          "a trouble of the settings file is told while the pane is closed");

    UiViewModel again = CONNECTING;
    again.revision = 4;
    again.rejoining = true;
    check(rig_frame(&again) && holds(&rig_list, UI_DRAW_TEXT, "mork.ui:rejoining"), "a rejoin's join says why");
    again.revision = 5;
    again.rejoining = false;
    check(rig_frame(&again) && !holds(&rig_list, UI_DRAW_TEXT, "mork.ui:rejoining"), "and a first join does not");
}

/* Renders `shown` through the same staleness disable and focus sync as ui_window_update. */
static UiRendered render_gated(UiInput *input, const UiHostView *shown)
{
    UiHostView drawn = *shown;
    drawn.disabled = shown->disabled || ui_input_list_stale(input, shown->list->panel);
    UiRendered rendered = imgui_frame(&drawn);
    ui_input_rendered(input, shown->list->panel, rendered.interactive);
    UiFocusChange focus = ui_input_sync_focus(input);
    if (focus != UI_FOCUS_NONE) {
        ui_render_focus(focus == UI_FOCUS_GAINED);
    }
    return rendered;
}

/* Routes a key through ui_input_event with the same live focus sync and ImGui delivery as
   ui_window_event (ui-test is headless and does not link sokol/ui_window.c). */
static UiInputAction gate_key(UiInput *input, const MorkDevtools *devtools, uint32_t devtools_key, uint32_t key_code,
                              bool pressed, ImGuiKey imgui_key)
{
    UiInputAction action = ui_input_event(input, devtools, (PanelKeys){ .devtools = devtools_key }, true, key_code, pressed);
    if (action.focus != UI_FOCUS_NONE) {
        ui_render_focus(action.focus == UI_FOCUS_GAINED);
    }
    if (action.route == UI_EVENT_IMGUI && imgui_key != ImGuiKey_None) {
        ImGuiIO_AddKeyEvent(igGetIO(), imgui_key, pressed);
    }
    return action;
}

/* A draw list built for another devtools panel state is stale and inert until one built for the
   live state arrives: Dear ImGui gets no events for it, its controls are drawn disabled and cannot
   act, and it holds no input of its own; live focus transitions clear Dear ImGui's queued and held
   input immediately. */
static void test_input_gate(void)
{
    constexpr uint32_t DEVTOOLS_KEY = 301; /* sokol's F12 */
    constexpr uint32_t DOWN_KEY = 264;     /* sokol's Down */
    constexpr uint32_t UP_KEY = 265;       /* sokol's Up */
    constexpr uint32_t SPACE_KEY = 32;     /* sokol's Space */
    const MorkDevtools devtools = {
        .enabled = 1,
        .tool_count = 1,
        .tools = { { .id = "flight", .key_code = 'F', .mode = MorkMovementMode_Fly } },
    };
    const MorkModeAdmission admissions[MORK_MOVEMENT_MODES] = {
        [MorkMovementMode_Walk] = MorkModeAdmission_Admitted,
        [MorkMovementMode_Fly] = MorkModeAdmission_Admitted,
    };

    /* (a) Base mod with only the panel open: Escape then '1' with no frame between them reaches
       play because the open draw list becomes stale and inert at once. */
    if (!check(rig_start(base_bytecode, base_bytecode_bytes) && rig_frame(&DEVTOOLS_OPEN),
               "the base mod draws the open devtools panel for the input gate: %s", ui_script_error(&rig))) {
        return;
    }
    UiHostView drawn = { .list = &rig_list, .error = "" };
    UiInput input = {};
    panels_observe(&input.panels, true, admissions);
    input.panels.open = PANEL_DEVTOOLS;
    UiRendered rendered = render_gated(&input, &drawn);
    check(rendered.interactive && rig_list.panel == PANEL_DEVTOOLS && !ui_input_stale(&input) && ui_input_holds(&input)
              && input.imgui_focused,
          "the open base panel is current, interactive, holds input, and focuses ImGui");
    check(gate_key(&input, &devtools, DEVTOOLS_KEY, '1', true, ImGuiKey_None).route == UI_EVENT_IMGUI,
          "while open and current, an unbound play key is held by ImGui");
    check(gate_key(&input, &devtools, DEVTOOLS_KEY, 'F', true, ImGuiKey_None).route == UI_EVENT_PANELS
              && panels_take(&input.panels).intent == UI_INTENT_TOOL,
          "while open, a tool key routes to devtools");

    UiInputAction esc =
        gate_key(&input, &devtools, DEVTOOLS_KEY, (uint32_t)MorkHeldKey_Escape, true, ImGuiKey_None);
    bool held_after_esc = ui_input_holds(&input);
    UiInputAction play_key = gate_key(&input, &devtools, DEVTOOLS_KEY, '1', true, ImGuiKey_None);
    UiInputAction tool_key = gate_key(&input, &devtools, DEVTOOLS_KEY, 'F', true, ImGuiKey_None);
    check(esc.route == UI_EVENT_PANELS && esc.focus == UI_FOCUS_LOST && input.panels.open == PANEL_NONE
              && ui_input_stale(&input) && !held_after_esc && play_key.route == UI_EVENT_PASS
              && tool_key.route == UI_EVENT_PASS,
          "Escape then '1' or 'F' with no frame between releases input and reaches play: esc=%d focus=%d open=%d "
          "held=%d play=%d tool=%d",
          (int)esc.route, (int)esc.focus, input.panels.open, held_after_esc, (int)play_key.route,
          (int)tool_key.route);

    /* F12 closing the panel then '1' with no frame between also reaches play. */
    UiInputAction reopen = gate_key(&input, &devtools, DEVTOOLS_KEY, DEVTOOLS_KEY, true, ImGuiKey_None);
    check(reopen.route == UI_EVENT_PANELS && reopen.focus == UI_FOCUS_GAINED && ui_input_holds(&input),
          "F12 re-opens the panel against the open list and regains focus");
    UiInputAction close_f12 = gate_key(&input, &devtools, DEVTOOLS_KEY, DEVTOOLS_KEY, true, ImGuiKey_None);
    check(close_f12.route == UI_EVENT_PANELS && close_f12.focus == UI_FOCUS_LOST && !ui_input_holds(&input)
              && gate_key(&input, &devtools, DEVTOOLS_KEY, '1', true, ImGuiKey_None).route == UI_EVENT_PASS,
          "F12 closing the panel then '1' with no frame between reaches play");

    /* (b) A custom panel window with a non-tool button (UI_INTENT_NONE) also stops holding input
       on Escape so '1' reaches play. */
    check(rig_run("return {ui = function(vm) return if vm.devtools then {tag = 'window', title = 'd', children = {"
                  "{tag = 'button', label = 'note'}}} else false end}",
                  &DEVTOOLS_OPEN),
          "custom devtools window with non-tool button builds");
    input = (UiInput){};
    panels_observe(&input.panels, true, admissions);
    input.panels.open = PANEL_DEVTOOLS;
    rendered = render_gated(&input, &drawn);
    UiInputAction custom_esc =
        gate_key(&input, &devtools, DEVTOOLS_KEY, (uint32_t)MorkHeldKey_Escape, true, ImGuiKey_None);
    UiInputAction custom_play = gate_key(&input, &devtools, DEVTOOLS_KEY, '1', true, ImGuiKey_None);
    check(rendered.interactive && rig_list.panel == PANEL_DEVTOOLS && custom_esc.route == UI_EVENT_PANELS
              && custom_esc.focus == UI_FOCUS_LOST && !ui_input_holds(&input) && custom_play.route == UI_EVENT_PASS,
          "custom panel window with non-tool button releases input on Escape and lets '1' reach play");

    /* From a closed rendered frame, F12 opening holds a following play key before the next frame
       arrives, without forwarding it to ImGui while the closed list is stale. */
    UiViewModel closed = DEVTOOLS_OPEN;
    closed.revision = 2;
    closed.devtools = (UiDevtools){};
    check(rig_start(base_bytecode, base_bytecode_bytes) && rig_frame(&closed),
          "the base mod draws the closed state: %s", ui_script_error(&rig));
    input = (UiInput){};
    panels_observe(&input.panels, true, admissions);
    render_gated(&input, &drawn);
    check(!ui_input_holds(&input) && rig_list.panel == PANEL_NONE, "closed and unrendered holds no input");
    UiInputAction open_f12 = gate_key(&input, &devtools, DEVTOOLS_KEY, DEVTOOLS_KEY, true, ImGuiKey_None);
    UiInputAction held_play = gate_key(&input, &devtools, DEVTOOLS_KEY, '1', true, ImGuiKey_None);
    check(open_f12.route == UI_EVENT_PANELS && open_f12.focus == UI_FOCUS_NONE && ui_input_stale(&input)
              && ui_input_holds(&input) && held_play.route == UI_EVENT_HELD,
          "F12 opening holds a following play key before the next frame without feeding stale ImGui: focus=%d "
          "play=%d",
          (int)open_f12.focus, (int)held_play.route);

    /* Non-playing interactive screens and playing-stage windows built for the closed state hold
       input as usual. */
    UiViewModel trust = { .revision = 3, .stage = UI_STAGE_TRUST, .address = "203.0.113.7:4000" };
    check(rig_start(base_bytecode, base_bytecode_bytes) && rig_frame(&trust), "trust screen draws");
    input = (UiInput){};
    panels_observe(&input.panels, false, nullptr);
    rendered = render_gated(&input, &drawn);
    check(rendered.interactive && rig_list.panel == PANEL_NONE && ui_input_holds(&input)
              && gate_key(&input, &devtools, DEVTOOLS_KEY, '1', true, ImGuiKey_None).route == UI_EVENT_IMGUI,
          "a non-playing interactive screen keeps holding input");

    /* (c) Persistent HUD rendered alongside an open devtools panel:
       - while open, Down + Space activates the flight toggle (UI_INTENT_TOOL);
       - Escape makes the open draw list stale and inert: focus is lost, '1' reaches play, and a
         navigation activation (Space) or direct ImGui Space against the stale open list changes no
         movement mode;
       - once a list built for the closed state arrives, the persistent HUD takes input again. */
    static const char PERSISTENT_HUD[] =
        "return {ui = function(vm) return {"
        "{tag = 'window', id = 'hud', title = 'hud', children = {"
        "{tag = 'button', label = 'quit', onClick = {verb = 'quit'}}}},"
        "vm.devtools and {tag = 'window', id = 'devtools', title = 'd', children = {"
        "{tag = 'toggle', label = 'flight', on = true, onClick = {verb = 'tool', tool = 'flight'}}}}"
        "} end}";
    check(rig_run(PERSISTENT_HUD, &DEVTOOLS_OPEN), "persistent HUD alongside open devtools panel builds");
    input = (UiInput){};
    panels_observe(&input.panels, true, admissions);
    input.panels.open = PANEL_DEVTOOLS;
    for (int frame = 0; frame < 3; frame++) {
        rendered = render_gated(&input, &drawn);
    }
    /* Navigate to the flight toggle and verify Space activates it while the open list is current. */
    gate_key(&input, &devtools, DEVTOOLS_KEY, DOWN_KEY, true, ImGuiKey_DownArrow);
    render_gated(&input, &drawn);
    gate_key(&input, &devtools, DEVTOOLS_KEY, DOWN_KEY, false, ImGuiKey_DownArrow);
    render_gated(&input, &drawn);
    gate_key(&input, &devtools, DEVTOOLS_KEY, SPACE_KEY, true, ImGuiKey_Space);
    UiAsk open_asked = {};
    for (int frame = 0; frame < 4; frame++) {
        if (frame == 1) {
            gate_key(&input, &devtools, DEVTOOLS_KEY, SPACE_KEY, false, ImGuiKey_Space);
        }
        UiRendered r = render_gated(&input, &drawn);
        if (r.asked.intent != UI_INTENT_NONE) {
            open_asked = r.asked;
        }
    }
    check(open_asked.intent == UI_INTENT_TOOL && open_asked.tool == 0,
          "while open, Space activates the focused flight toggle: intent=%d tool=%u", (int)open_asked.intent,
          (unsigned)open_asked.tool);

    UiInputAction hud_esc =
        gate_key(&input, &devtools, DEVTOOLS_KEY, (uint32_t)MorkHeldKey_Escape, true, ImGuiKey_None);
    UiInputAction hud_play = gate_key(&input, &devtools, DEVTOOLS_KEY, '1', true, ImGuiKey_None);
    UiInputAction stale_space = gate_key(&input, &devtools, DEVTOOLS_KEY, SPACE_KEY, true, ImGuiKey_Space);
    check(hud_esc.route == UI_EVENT_PANELS && hud_esc.focus == UI_FOCUS_LOST && input.panels.open == PANEL_NONE
              && ui_input_stale(&input) && !ui_input_holds(&input) && hud_play.route == UI_EVENT_PASS
              && stale_space.route == UI_EVENT_PASS,
          "with a persistent HUD, Escape makes the open list stale so '1' and Space pass to play: esc=%d focus=%d "
          "play=%d space=%d",
          (int)hud_esc.route, (int)hud_esc.focus, (int)hud_play.route, (int)stale_space.route);

    /* Even if a click or Space reaches ImGui while it renders the stale open list, the list is drawn
       disabled and its old tool toggle cannot ask for a movement mode change. The renderer reports
       no position for a toggle, so the clicks sweep the screen. */
    ImGuiIO *io = igGetIO();
    ImGuiIO_AddKeyEvent(io, ImGuiKey_Space, true);
    UiAsk stale_asked = {};
    for (int frame = 0; frame < 4; frame++) {
        if (frame == 1) {
            ImGuiIO_AddKeyEvent(io, ImGuiKey_Space, false);
        }
        UiRendered stale_rendered = render_gated(&input, &drawn);
        if (stale_rendered.asked.intent != UI_INTENT_NONE) {
            stale_asked = stale_rendered.asked;
        }
    }
    constexpr int SWEEP_STEP = 6;
    for (int y = 0; y < 240; y += SWEEP_STEP) {
        for (int x = 0; x < 320; x += SWEEP_STEP) {
            ImGuiIO_AddMousePosEvent(io, (float)x, (float)y);
            ImGuiIO_AddMouseButtonEvent(io, 0, true);
            UiRendered pressed_at = render_gated(&input, &drawn);
            ImGuiIO_AddMouseButtonEvent(io, 0, false);
            UiRendered released_at = render_gated(&input, &drawn);
            if (pressed_at.asked.intent != UI_INTENT_NONE) {
                stale_asked = pressed_at.asked;
            }
            if (released_at.asked.intent != UI_INTENT_NONE) {
                stale_asked = released_at.asked;
            }
        }
    }
    ImGuiIO_AddMousePosEvent(io, -1.0f, -1.0f);
    check(stale_asked.intent == UI_INTENT_NONE,
          "after Escape, activating the stale open list's tool toggle changes no movement mode: intent=%d",
          (int)stale_asked.intent);

    /* Once a draw list built for the closed state arrives, the persistent HUD is current again,
       regains focus, holds input, and its quit button clicks through. */
    check(rig_frame(&closed), "persistent HUD draws for the closed panel state: %s", ui_script_error(&rig));
    for (int frame = 0; frame < 3; frame++) {
        rendered = render_gated(&input, &drawn);
    }
    UiInputAction hud_again = gate_key(&input, &devtools, DEVTOOLS_KEY, '1', true, ImGuiKey_None);
    UiIntent hud_clicked = imgui_click(&drawn, UI_INTENT_QUIT);
    check(rig_list.panel == PANEL_NONE && !ui_input_stale(&input) && rendered.interactive && ui_input_holds(&input)
              && input.imgui_focused && hud_again.route == UI_EVENT_IMGUI && hud_clicked == UI_INTENT_QUIT,
          "once the closed list arrives, the persistent HUD takes input and clicks again: interactive=%d holds=%d "
          "route=%d clicked=%d",
          rendered.interactive, ui_input_holds(&input), (int)hud_again.route, (int)hud_clicked);

    /* Rapid toggle with a navigation key between frames: open panel -> Down down -> Escape ->
       Down up (into play, never sent to ImGui) -> F12 reopen before next frame. Live focus loss
       clears ImGui's queued and held input so Down is not stuck after reopening. */
    check(rig_start(base_bytecode, base_bytecode_bytes) && rig_frame(&DEVTOOLS_OPEN),
          "base mod open panel builds for rapid-toggle focus check");
    input = (UiInput){};
    panels_observe(&input.panels, true, admissions);
    input.panels.open = PANEL_DEVTOOLS;
    render_gated(&input, &drawn);

    /* Case A: Down pressed and panel toggled all before the next frame. */
    UiInputAction down_in = gate_key(&input, &devtools, DEVTOOLS_KEY, DOWN_KEY, true, ImGuiKey_DownArrow);
    UiInputAction lost =
        gate_key(&input, &devtools, DEVTOOLS_KEY, (uint32_t)MorkHeldKey_Escape, true, ImGuiKey_None);
    UiInputAction down_out = gate_key(&input, &devtools, DEVTOOLS_KEY, DOWN_KEY, false, ImGuiKey_DownArrow);
    UiInputAction gained = gate_key(&input, &devtools, DEVTOOLS_KEY, DEVTOOLS_KEY, true, ImGuiKey_None);
    render_gated(&input, &drawn);
    check(down_in.route == UI_EVENT_IMGUI && lost.focus == UI_FOCUS_LOST && down_out.route == UI_EVENT_PASS
              && gained.focus == UI_FOCUS_GAINED && !igIsKeyDown(ImGuiKey_DownArrow),
          "same-frame rapid Escape+F12 toggle clears queued DownArrow in ImGui: lost=%d gained=%d down=%d",
          (int)lost.focus, (int)gained.focus, igIsKeyDown(ImGuiKey_DownArrow));

    /* Case B: Down already held across a frame, then Escape -> Down up into play -> F12 reopen
       before the next frame, followed by a fresh Up key press to confirm ImGui still takes input. */
    gate_key(&input, &devtools, DEVTOOLS_KEY, DOWN_KEY, true, ImGuiKey_DownArrow);
    render_gated(&input, &drawn);
    bool was_down = igIsKeyDown(ImGuiKey_DownArrow);
    lost = gate_key(&input, &devtools, DEVTOOLS_KEY, (uint32_t)MorkHeldKey_Escape, true, ImGuiKey_None);
    down_out = gate_key(&input, &devtools, DEVTOOLS_KEY, DOWN_KEY, false, ImGuiKey_DownArrow);
    gained = gate_key(&input, &devtools, DEVTOOLS_KEY, DEVTOOLS_KEY, true, ImGuiKey_None);
    UiInputAction up_in = gate_key(&input, &devtools, DEVTOOLS_KEY, UP_KEY, true, ImGuiKey_UpArrow);
    render_gated(&input, &drawn);
    check(was_down && lost.focus == UI_FOCUS_LOST && down_out.route == UI_EVENT_PASS
              && gained.focus == UI_FOCUS_GAINED && up_in.route == UI_EVENT_IMGUI && !igIsKeyDown(ImGuiKey_DownArrow)
              && igIsKeyDown(ImGuiKey_UpArrow),
          "cross-frame rapid Escape+F12 toggle clears held DownArrow while keeping ImGui responsive: was=%d down=%d "
          "up=%d",
          was_down, igIsKeyDown(ImGuiKey_DownArrow), igIsKeyDown(ImGuiKey_UpArrow));
    ImGuiIO_AddKeyEvent(io, ImGuiKey_UpArrow, false);
    ImGuiIO_AddMousePosEvent(io, -1.0f, -1.0f);
    imgui_frame(&drawn);
}

/* --- the base mod ---------------------------------------------------------------------------- */

/* Keys in the core's text form, which the mod shows as it is given. */
static const char OFFERED_KEY[] = "0ffe4ed0 00000000 00000000 00000000 00000000 00000000 00000000 00000000";
static const char PINNED_KEY[] = "000919ed 00000000 00000000 00000000 00000000 00000000 00000000 00000000";
static_assert(sizeof OFFERED_KEY == MORK_KEY_TEXT_BYTES && sizeof PINNED_KEY == MORK_KEY_TEXT_BYTES);

static UiViewModel stage_view(UiStage stage, MorkDecline decline, uint64_t revision)
{
    UiViewModel view = { .revision = revision, .stage = stage, .decline = decline, .address = "203.0.113.7:4000" };
    if (stage == UI_STAGE_DECLINED) {
        snprintf(view.reason, sizeof view.reason, "the reason for %s", UI_DECLINE_NAMES[decline]);
    }
    if (stage == UI_STAGE_TRUST || stage == UI_STAGE_CHANGED || stage == UI_STAGE_UNTRUSTED) {
        snprintf(view.key, sizeof view.key, "%s", OFFERED_KEY);
    }
    /* The key the player trusted is shown until they forget it. */
    if (stage == UI_STAGE_CHANGED || stage == UI_STAGE_KNOWN_SERVER) {
        snprintf(view.pinned, sizeof view.pinned, "%s", PINNED_KEY);
    }
    if (stage == UI_STAGE_KNOWN_SERVERS_UNUSABLE) {
        snprintf(view.known_servers, sizeof view.known_servers, "%s", "/home/player/.local/share/mork/known_servers");
    }
    return view;
}

/* The view of a game that did not start for `failure`, as the window fills it: no server, the
   content's words, the player's folder for their key, and the core's answer where it is one. */
static UiViewModel not_started_view(MorkStartFailure failure, uint64_t revision)
{
    UiViewModel view = { .revision = revision, .stage = UI_STAGE_NOT_STARTED, .start_failure = failure };
    snprintf(view.start_reason, sizeof view.start_reason, "the words for %s", UI_START_FAILURE_NAMES[failure]);
    if (ui_is_key_failure(failure)) {
        snprintf(view.player_folder, sizeof view.player_folder, "%s", "/home/player/.local/share/mork");
    }
    if (failure == MorkStartFailure_ConfigError || failure == MorkStartFailure_CoreNotStarted) {
        view.start_result = MorkResult_StartFailed;
    }
    return view;
}

/* A screen that asks the player to choose: its text, and its buttons, which are those of
   `intents` and click to them. */
static void check_buttons(const UiViewModel *view, const char *text, const UiIntent *intents, uint32_t count)
{
    const char *stage = UI_STAGE_NAMES[view->stage];
    check(rig_frame(view), "the base mod draws %s: %s", stage, ui_script_error(&rig));
    check(holds(&rig_list, UI_DRAW_TEXT, text), "%s says \"%s\"", stage, text);
    check(count_ops(&rig_list, UI_DRAW_BUTTON) == count, "%s has %u buttons", stage, count);
    UiHostView drawn = { .list = &rig_list, .error = "" };
    check(imgui_frame(&drawn).interactive, "%s takes the player's input", stage);
    for (uint32_t i = 0; i < count; i++) {
        check(imgui_click(&drawn, intents[i]) == intents[i], "%s's %s, clicked, asks for it", stage,
              UI_INTENT_VERBS[intents[i]]);
    }
    drawn.disabled = true;
    check(imgui_click(&drawn, intents[0]) == UI_INTENT_NONE, "%s greyed out asks for nothing", stage);
}

static void check_choice(const UiViewModel *view, const char *text, UiIntent first, UiIntent second)
{
    check_buttons(view, text, (const UiIntent[]){ first, second }, 2);
}

/* A screen that ended the join, which offers to try again or quit. */
static void check_ended(const UiViewModel *view, const char *text)
{
    check_choice(view, text, UI_INTENT_RETRY, UI_INTENT_QUIT);
}

/* The stage a done visit is shown as: the cause a join ended for comes first, then what could
   be tried again, and a visit that cannot be tried again was played. */
static void test_ended_visit_stage(void)
{
    Visit visit = {};
    check(ui_stage_of_ended_visit(&visit, false, false) == UI_STAGE_PLAYING, "a visit played is the playing stage");
    check(ui_stage_of_ended_visit(&visit, true, false) == UI_STAGE_FAILED, "a join that failed, for no cause, is failed");
    visit.decline = MorkDecline_ServerFull;
    check(ui_stage_of_ended_visit(&visit, true, false) == UI_STAGE_DECLINED, "a decline is declined");
    visit.cause = VISIT_CAUSE_REPLACED;
    check(ui_stage_of_ended_visit(&visit, true, false) == UI_STAGE_REPLACED, "a cause wins over a decline");
    check(ui_stage_of_ended_visit(&visit, false, false) == UI_STAGE_REPLACED, "a replaced session is told though played");
    visit.cause = VISIT_CAUSE_OTHER_CONTENT;
    check(ui_stage_of_ended_visit(&visit, true, false) == UI_STAGE_OTHER_CONTENT, "other content is told");
    check(ui_stage_of_ended_visit(&visit, false, false) == UI_STAGE_OTHER_CONTENT, "other content is told though played");
    visit.cause = VISIT_CAUSE_NONE;
    visit.failure = MorkFailure_Cache;
    check(ui_stage_of_ended_visit(&visit, true, false) == UI_STAGE_CACHE_UNUSABLE, "a cache that cannot be written is told");
    visit.failure = MorkFailure_Pins;
    check(ui_stage_of_ended_visit(&visit, true, false) == UI_STAGE_KNOWN_SERVERS_UNUSABLE,
          "known servers that cannot be kept are told first");
    visit.failure = MorkFailure_None;
    visit.trust.verdict = MorkTrustVerdict_Changed;
    check(ui_stage_of_ended_visit(&visit, true, false) == UI_STAGE_CHANGED, "a changed key is told");
    check(ui_stage_of_ended_visit(&visit, true, true) == UI_STAGE_KNOWN_SERVER, "the known server is shown over it");
    visit.forgotten = true;
    check(ui_stage_of_ended_visit(&visit, true, true) == UI_STAGE_FORGOTTEN, "a key forgotten is told");
    visit.forgotten = false;
    visit.trust.verdict = MorkTrustVerdict_Refused;
    check(ui_stage_of_ended_visit(&visit, true, false) == UI_STAGE_UNTRUSTED, "a key refused is told");
}

/* The stage of a visit that holds a session: a rejoin's leave is a join under way, a plain leave is not. */
static void test_session_visit_stage(void)
{
    Visit visit = { .stage = VISIT_LISTEN };
    check(ui_stage_of_session(&visit) == UI_STAGE_PLAYING, "a session listened to is played");
    visit.stage = VISIT_LEAVE;
    check(ui_stage_of_session(&visit) == UI_STAGE_PLAYING, "a leave at the end of a visit still shows playing");
    visit.rejoining = true;
    check(ui_stage_of_session(&visit) == UI_STAGE_CONNECTING, "the leave of a rejoin shows as joining");
    visit.stage = VISIT_LISTEN;
    check(ui_stage_of_session(&visit) == UI_STAGE_PLAYING, "a session held is played, whatever its history");
}

static void test_base_mod(void)
{
    check(rig_start_with_text(base_bytecode, base_bytecode_bytes, "mork.ui:joining\0Titel\0")
              && rig_frame(&CONNECTING) && holds(&rig_list, UI_DRAW_WINDOW, "Titel")
              && holds(&rig_list, UI_DRAW_TEXT, "mork.ui:connecting"),
          "the script shows the selected language and names a missing translation");
    check(rig_start_with_text(base_bytecode, base_bytecode_bytes, "mork.ui:connecting\0<{}> verbinden\0")
              && rig_frame(&CONNECTING) && holds(&rig_list, UI_DRAW_TEXT, "<127.0.0.1:4000> verbinden"),
          "the translation places words on either side of the address");
    check(!rig_run("local t = ... t.x = 'changed' return {ui = function() return false end}", &CONNECTING)
              && strstr(ui_script_error(&rig), "readonly") != nullptr,
          "the translation table is read-only: %s", ui_script_error(&rig));
    if (!check(rig_start(base_bytecode, base_bytecode_bytes), "the base mod loads: %s",
               ui_script_error(&rig))) {
        return;
    }
    uint64_t revision = 1;
    UiViewModel view = stage_view(UI_STAGE_CONNECTING, MorkDecline_None, revision++);
    check(rig_frame(&view), "the base mod draws connecting: %s", ui_script_error(&rig));
    check(holds(&rig_list, UI_DRAW_TEXT, view.address) && count_ops(&rig_list, UI_DRAW_BUTTON) == 0,
          "connecting names the server and has no button");
    UiHostView drawn = { .list = &rig_list, .error = "" };
    check(!imgui_frame(&drawn).interactive, "connecting leaves the player's input to the game");

    for (int decline = MorkDecline_None + 1; decline < MORK_DECLINE_TEXTS; decline++) {
        /* A retired code is never in a view. */
        if (UI_DECLINE_NAMES[decline] == nullptr) {
            continue;
        }
        /* The name table above excludes retired values; the analyzer cannot see its definition. */
        // NOLINTNEXTLINE(clang-analyzer-optin.core.EnumCastOutOfRange)
        view = stage_view(UI_STAGE_DECLINED, (MorkDecline)decline, revision++);
        check_ended(&view, view.reason);
    }
    view = stage_view(UI_STAGE_FAILED, MorkDecline_None, revision++);
    check_ended(&view, "ended");

    view = stage_view(UI_STAGE_TRUST, MorkDecline_None, revision++);
    check_choice(&view, view.key, UI_INTENT_TRUST, UI_INTENT_LEAVE);
    check(holds(&rig_list, UI_DRAW_TEXT, view.address), "trust names the server");
    /* A changed key is refused, never accepted from its screen: the most it offers is the known
       server, where the key trusted can be forgotten. */
    view = stage_view(UI_STAGE_CHANGED, MorkDecline_None, revision++);
    check_buttons(&view, view.pinned, (const UiIntent[]){ UI_INTENT_RETRY, UI_INTENT_QUIT, UI_INTENT_KNOWN_SERVER }, 3);
    check(holds(&rig_list, UI_DRAW_TEXT, view.key), "changed shows the key offered beside the one trusted");
    view = stage_view(UI_STAGE_KNOWN_SERVER, MorkDecline_None, revision++);
    check_choice(&view, view.pinned, UI_INTENT_FORGET, UI_INTENT_BACK);
    check(holds(&rig_list, UI_DRAW_TEXT, view.address), "the known server names the server");
    check(!holds(&rig_list, UI_DRAW_TEXT, OFFERED_KEY), "the known server shows no key to accept");
    /* Forgetting is waited out, with nothing to press meanwhile. */
    view = stage_view(UI_STAGE_FORGETTING, MorkDecline_None, revision++);
    check(rig_frame(&view), "the base mod draws forgetting: %s", ui_script_error(&rig));
    check(holds(&rig_list, UI_DRAW_TEXT, view.address) && count_ops(&rig_list, UI_DRAW_BUTTON) == 0,
          "forgetting names the server and has no button");
    check(!imgui_frame(&drawn).interactive, "forgetting leaves the player's input to the game");
    /* Once forgotten, the screen offers a retry and no longer shows the old key. */
    view = stage_view(UI_STAGE_FORGOTTEN, MorkDecline_None, revision++);
    check_ended(&view, view.address);
    check(!holds(&rig_list, UI_DRAW_TEXT, PINNED_KEY), "a forgotten key is not shown");
    view = stage_view(UI_STAGE_UNTRUSTED, MorkDecline_None, revision++);
    check_ended(&view, view.address);
    view = stage_view(UI_STAGE_KNOWN_SERVERS_UNUSABLE, MorkDecline_None, revision++);
    check_ended(&view, view.known_servers);
    view = stage_view(UI_STAGE_CACHE_UNUSABLE, MorkDecline_None, revision++);
    check_ended(&view, "cache folder");
    /* A join that began and ended for a cause of its own is told it, and offers only to quit. */
    view = stage_view(UI_STAGE_REPLACED, MorkDecline_None, revision++);
    check_buttons(&view, "another copy of the game", (const UiIntent[]){ UI_INTENT_QUIT }, 1);
    check(!holds(&rig_list, UI_DRAW_TEXT, "is not the content this server announced") && holds(&rig_list, UI_DRAW_TEXT, view.address),
          "replaced says it is replaced, names the server, and says nothing of other content");
    view = stage_view(UI_STAGE_OTHER_CONTENT, MorkDecline_None, revision++);
    check_buttons(&view, "is not the content this server announced", (const UiIntent[]){ UI_INTENT_QUIT }, 1);
    check(!holds(&rig_list, UI_DRAW_TEXT, "another copy of the game") && holds(&rig_list, UI_DRAW_TEXT, view.address),
          "other content says it is other content, names the server, and says nothing of a replaced one");
    /* A game that did not start says why, and offers only to quit: there is nothing to try again
       until the player has mended it. */
    char answer[32];
    snprintf(answer, sizeof answer, ": %u", (unsigned)MorkResult_StartFailed);
    for (int failure = MorkStartFailure_None + 1; failure < MORK_START_FAILURE_TEXTS; failure++) {
        view = not_started_view((MorkStartFailure)failure, revision++);
        const char *name = UI_START_FAILURE_NAMES[failure];
        check_buttons(&view, view.start_reason, (const UiIntent[]){ UI_INTENT_QUIT }, 1);
        check(holds(&rig_list, UI_DRAW_TEXT, "/home/player/") == ui_is_key_failure((MorkStartFailure)failure),
              "%s names the player's folder only for their key", name);
        check(holds(&rig_list, UI_DRAW_TEXT, answer) == (view.start_result != MorkResult_Ok),
              "%s gives the core's answer only where it is one", name);
    }
    /* A folder as long as the client takes is shown whole. */
    view = not_started_view(MorkStartFailure_KeyUnreadable, revision++);
    memset(view.player_folder, 'f', sizeof view.player_folder - 1);
    view.player_folder[0] = '/';
    check(rig_frame(&view) && holds(&rig_list, UI_DRAW_TEXT, view.player_folder)
              && !holds(&rig_list, UI_DRAW_TEXT, "..."),
          "key-unreadable names a folder as long as the client takes whole");

    view = stage_view(UI_STAGE_PLAYING, MorkDecline_None, revision++);
    check(rig_frame(&view) && rig_list.cmd_count == 0, "playing shows nothing");
    check(!imgui_frame(&drawn).interactive, "playing leaves the player's input to the game");

    view = stage_view(UI_STAGE_PLAYING, MorkDecline_None, revision++);
    view.seen_horizontal_m = 96;
    view.seen_vertical_m = 64;
    static const char *const CAUSE_WORDS[UI_VIEW_BOUNDS] = {
        [MorkViewBound_Server] = "server",
        [MorkViewBound_Memory] = "memory",
        [MorkViewBound_Gpu] = "graphics card",
    };
    for (int bound = MorkViewBound_Server; bound < UI_VIEW_BOUNDS; bound++) {
        view.notice = (MorkViewBound)bound;
        view.revision = revision++;
        check(rig_frame(&view) && count_ops(&rig_list, UI_DRAW_WINDOW) == 1
                  && holds(&rig_list, UI_DRAW_TEXT, CAUSE_WORDS[bound]) && holds(&rig_list, UI_DRAW_TEXT, "96 m")
                  && holds(&rig_list, UI_DRAW_TEXT, "64 m"),
              "a view distance short for the %s is told in words of its own: %s", UI_VIEW_CAUSE_NAMES[bound],
              ui_script_error(&rig));
        check(!imgui_frame(&drawn).interactive, "the notice leaves the player's input to the game");
    }
    view.devtools.open = true;
    view.revision = revision++;
    check(rig_frame(&view) && count_ops(&rig_list, UI_DRAW_WINDOW) == 2, "the notice stands beside the devtools");
    view.devtools.open = false;
    view.revision = 1;
    view.notice = MorkViewBound_Memory;
    check(rig_start_with_text(base_bytecode, base_bytecode_bytes, "mork.ui:view_memory\0<{} by {}>\0")
              && rig_frame(&view) && holds(&rig_list, UI_DRAW_TEXT, "<96 by 64>"),
          "the notice names the view distance in metres: %s", ui_script_error(&rig));
}

/* The notice is filled for a session that something kept short, while it is new and the player is in it. */
static void test_view_notice(void)
{
    Visit visit = { .stage = VISIT_LISTEN, .opened_ms = 1000,
                    .plan = { .bound = MorkViewBound_Gpu, .view = { .horizontal = 96, .vertical = 64 } } };
    UiViewModel view = {};
    ui_view_notice(&view, &visit, 1000, 500);
    check(view.notice == MorkViewBound_Gpu && view.seen_horizontal_m == 96 && view.seen_vertical_m == 64,
          "a short view distance is told as the session opens");
    UiViewModel late = {};
    ui_view_notice(&late, &visit, 1499, 500);
    check(late.notice == MorkViewBound_Gpu, "and until its time is up");
    UiViewModel past = {};
    ui_view_notice(&past, &visit, 1500, 500);
    check(past.notice == MorkViewBound_Nothing && !ui_view_model_same(&view, &past), "and no longer");
    visit.stage = VISIT_LEAVE;
    UiViewModel left = {};
    ui_view_notice(&left, &visit, 1000, 500);
    check(left.notice == MorkViewBound_Nothing, "a session being left says nothing");
    visit.stage = VISIT_LISTEN;
    visit.plan.bound = MorkViewBound_Nothing;
    UiViewModel full = {};
    ui_view_notice(&full, &visit, 1000, 500);
    check(full.notice == MorkViewBound_Nothing, "a view distance nothing cut short is not told of");
}

/* --- cases on the host's thread -------------------------------------------------------------- */

/* Spins inside one C call, where no interrupt reaches: the host must abandon its thread, which
   spins on at the lowest priority until the tests end. */
static int hang(lua_State *L)
{
    (void)L;
    for (volatile uint64_t spins = 0;; spins++) {
    }
    return 0;
}

static const luaL_Reg CASE_GLOBALS[] = {
    { "hang", hang },
    { nullptr, nullptr },
};

typedef enum {
    WANT_LIST,      /* `-- expect: list`: it draws, with no error */
    WANT_BAD,       /* `-- expect: bad <text>`: it draws, with a bad node saying <text> */
    WANT_CUT,       /* `-- expect: cut`: it draws a list cut short */
    WANT_ERROR,     /* `-- expect: error <text>`: the host says <text> */
    WANT_ABANDONED, /* `-- expect: abandoned`: the host leaves its thread */
} Want;

typedef struct Case {
    const char *name;
    Want want;
    char text[LINE_BYTES];
    char source[SOURCE_BYTES];
} Case;

static bool read_case(const char *path, Case *out)
{
    FILE *file = open_file(path, "rb");
    check(file != nullptr, "the case %s can be read", path);
    if (file == nullptr) {
        return false;
    }
    size_t bytes = fread(out->source, 1, sizeof out->source - 1, file);
    fclose(file);
    out->source[bytes] = '\0';
    const char *expect = strstr(out->source, "-- expect: ");
    check(expect != nullptr, "the case %s says what it expects", path);
    if (expect == nullptr) {
        return false;
    }
    char line[LINE_BYTES];
    expect += strlen("-- expect: ");
    snprintf(line, sizeof line, "%.*s", (int)strcspn(expect, "\r\n"), expect);
    static const struct {
        const char *word;
        Want want;
    } WANTS[] = { { "list", WANT_LIST }, { "bad ", WANT_BAD }, { "cut", WANT_CUT },
                  { "error ", WANT_ERROR }, { "abandoned", WANT_ABANDONED } };
    for (size_t i = 0; i < sizeof WANTS / sizeof WANTS[0]; i++) {
        size_t length = strlen(WANTS[i].word);
        if (strncmp(line, WANTS[i].word, length) == 0) {
            out->want = WANTS[i].want;
            snprintf(out->text, sizeof out->text, "%s", line + length);
            return true;
        }
    }
    return check(false, "the case %s expects '%s', which is no expectation", path, line);
}

/* Whether a case that draws has drawn what it should, once it has drawn enough. */
static bool drew_as_wanted(const Case *c, const UiHostView *view)
{
    switch (c->want) {
    case WANT_LIST:
        return view->error[0] == '\0';
    case WANT_BAD:
        return holds(view->list, UI_DRAW_BAD, c->text);
    case WANT_CUT:
        return view->list->cut != UI_CUT_NONE;
    case WANT_ERROR:
    case WANT_ABANDONED:
        break;
    }
    return false;
}

static UiHostConfig case_config(const char *name, const char *bytecode, size_t bytes)
{
    return (UiHostConfig){
        .script_name = name,
        .bytecode = bytecode,
        .bytecode_bytes = bytes,
        .translations = settings_base.translations,
        .script_heap_bytes = base.script_heap_bytes,
        .script_keeps_bytes = base.script_keeps_bytes,
        .frame_budget_ns = base.frame_budget_ns,
        .window_frames = base.window_frames,
        .load_budget_ns = base.load_budget_ns,
        .grace_ns = base.grace_ns,
        .extra_globals = CASE_GLOBALS,
    };
}

/* Runs a case on the host, a frame every FRAME_MS with a new view each, drawing every list it
   gets, until it does what it expects or CASE_CAP_MS passes. */
static void run_case(const char *path)
{
    static Case c;
    c = (Case){ .name = path };
    if (!read_case(path, &c)) {
        return;
    }
    uint64_t start = now_ms(); /* wall: guard */
    size_t bytes = 0;
    char *bytecode = ui_host_compile(c.source, strlen(c.source), &bytes);
    UiHostConfig config = case_config(path, bytecode, bytes);
    size_t footprint = ui_host_footprint(&config);
    void *block = block_alloc(footprint, UI_HOST_ALIGNMENT);
    char why[LINE_BYTES] = "";
    UiHost *host = block != nullptr ? ui_host_start(block, footprint, &config, why, sizeof why) : nullptr;
    ui_host_free_bytecode(bytecode);
    if (!check(host != nullptr, "the case %s starts: %s", path, why)) {
        block_free(block);
        return;
    }
    bool done = false;
    uint64_t lists = 0;
    uint64_t last_seq = 0;
    UiHostView view = { .error = "" }; /* The hang guard can expire before the first poll. */
    /* wall: guard */
    for (uint64_t revision = 1; !done && now_ms() - start < CASE_CAP_MS; revision++) {
        UiViewModel model = stage_view(revision % 2 ? UI_STAGE_CONNECTING : UI_STAGE_FAILED, MorkDecline_None, revision);
        ui_host_post(host, &model);
        view = ui_host_view(host);
        imgui_frame(&view);
        if (view.list->seq != last_seq) {
            last_seq = view.list->seq;
            lists++;
        }
        if (c.want == WANT_ERROR) {
            done = strstr(view.error, c.text) != nullptr;
        } else if (c.want == WANT_ABANDONED) {
            done = strstr(view.error, "abandoned") != nullptr;
        } else if (lists >= CASE_LISTS) {
            done = true;
            check(drew_as_wanted(&c, &view), "the case %s drew %llu lists, not as it expects (error: %s)", path,
                  (unsigned long long)lists, view.error);
        }
        sleep_ms(FRAME_MS); /* wall: pace */
    }
    /* The view lies in the block, which is freed with the host. */
    char said[LINE_BYTES];
    snprintf(said, sizeof said, "%s", view.error[0] != '\0' ? view.error : "no error");
    check(done, "the case %s did not do what it expects in %llu ms; it said: %s", path,
          (unsigned long long)CASE_CAP_MS, said);
    uint64_t stopping = now_ms(); /* wall: report */
    bool ended = ui_host_stop(host, STOP_WAIT_MS);
    uint64_t stopped = now_ms(); /* wall: report */
    if (ended) {
        block_free(block);
    }
    check(ended || c.want == WANT_ABANDONED, "the case %s's thread ended", path);
    printf("case %s: %s in %llu ms, stopped in %llu ms: %s\n", path, done ? "ok" : "FAILED",
           (unsigned long long)(stopped - start), (unsigned long long)(stopped - stopping), said);
}

/* --- allocation after start ------------------------------------------------------------------ */

#if defined(__SANITIZE_ADDRESS__)
/* Frames of the base mod before allocations are counted, every stage drawn once, and while they
   are. */
constexpr int WARM_FRAMES = 40;
constexpr int COUNTED_FRAMES = 400;
static atomic_bool counting;
static atomic_uint_fast64_t allocations;

static void on_malloc(const volatile void *allocation, size_t bytes)
{
    (void)allocation;
    (void)bytes;
    if (atomic_load_explicit(&counting, memory_order_relaxed)) {
        atomic_fetch_add_explicit(&allocations, 1, memory_order_relaxed);
    }
}

static void on_free(const volatile void *allocation)
{
    (void)allocation;
}
#endif

/* Runs the base mod on its thread through every stage, drawing each frame, and counts what the
   process allocates meanwhile, on any thread: once started, the UI has its block alone. */
static void test_no_allocation_after_start(void)
{
#if defined(__SANITIZE_ADDRESS__)
    __sanitizer_install_malloc_and_free_hooks(on_malloc, on_free);
    UiHostConfig config = case_config(base.script_name, base_bytecode, base_bytecode_bytes);
    config.extra_globals = nullptr;
    size_t footprint = ui_host_footprint(&config);
    void *block = block_alloc(footprint, UI_HOST_ALIGNMENT);
    char why[LINE_BYTES] = "";
    UiHost *host = ui_host_start(block, footprint, &config, why, sizeof why);
    if (!check(host != nullptr, "the base mod starts on the host: %s", why)) {
        return;
    }
    for (int frame = 0; frame < WARM_FRAMES + COUNTED_FRAMES; frame++) {
        if (frame == WARM_FRAMES) {
            atomic_store(&counting, true);
        }
        UiStage stage = (UiStage)(frame / 10 % UI_STAGES);
        UiViewModel model = stage_view(stage, MorkDecline_ServerFull, (uint64_t)(frame / 10 + 1));
        ui_host_post(host, &model);
        UiHostView view = ui_host_view(host);
        imgui_frame(&view);
        sleep_ms(FRAME_MS); /* wall: pace */
    }
    atomic_store(&counting, false);
    uint64_t counted = atomic_load(&allocations);
    check(counted == 0, "%llu allocations outside the UI's block after start", (unsigned long long)counted);
    uint64_t stopping = now_ms(); /* wall: report */
    check(ui_host_stop(host, STOP_WAIT_MS), "the base mod's thread ends");
    uint64_t stopped = now_ms(); /* wall: report */
    block_free(block);
    printf("allocations after start: %llu over %d frames; stopped in %llu ms\n", (unsigned long long)counted,
           COUNTED_FRAMES, (unsigned long long)(stopped - stopping));
#else
    printf("allocations after start: counted only under ASan\n");
#endif
}

/* Frames each screen is drawn for at the floor: enough for a window to fit itself to what it holds. */
constexpr int FLOOR_FRAMES = 4;

/* Text outside the client's glyphs, up to the last codepoint the glyph index holds: drawn, it marks
   the index to its end and draws the replacement character. */
static const char OUTSIDE_THE_GLYPHS[] = "\u0100 \u4E16\u754C \U0001F600 \uFFFF";

/* The draw heap's floor holds the font at the largest text with every glyph baked, and the base mod's
   every screen drawn: content can then ask for no less memory than the font at any size it allows
   needs. A floor too small fills the heap, which aborts (ui_pool_imgui_alloc). The atlas is whole
   once configured: no text, however foreign, grows it. Only the memory is judged here: at the largest
   text a screen may be wider than the tests' window, and its buttons out of the reach of a click. */
static void test_draw_heap_floor(void)
{
    imgui_close();
    size_t floor = (size_t)MORK_UI_MIN_DRAW_HEAP_KIB << 10;
    if (!imgui_open(floor, (float)MORK_UI_MAX_TEXT_PX)
        || !check(rig_start(base_bytecode, base_bytecode_bytes), "the base mod loads: %s", ui_script_error(&rig))) {
        return;
    }
    /* The first frame hands the renderer the atlas configure baked; nothing after may change it. */
    imgui_text_frame("");
    unsigned changes = texture_changes;
    uint64_t revision = 1;
    for (int stage = 0; stage < UI_STAGES; stage++) {
        UiViewModel view = stage == UI_STAGE_NOT_STARTED
                             ? not_started_view(MorkStartFailure_KeyUnreadable, revision++)
                             : stage_view((UiStage)stage, MorkDecline_ServerFull, revision++);
        check(rig_frame(&view), "the base mod draws %s at the floor: %s", UI_STAGE_NAMES[stage], ui_script_error(&rig));
        UiHostView drawn = { .list = &rig_list, .error = "" };
        for (int frame = 0; frame < FLOOR_FRAMES; frame++) {
            imgui_frame(&drawn);
        }
    }
    for (int frame = 0; frame < FLOOR_FRAMES; frame++) {
        imgui_text_frame(OUTSIDE_THE_GLYPHS);
    }
    check(texture_changes == changes, "the font's atlas is whole once configured: %u changes after",
          texture_changes - changes);
    printf("draw heap at its floor: %zu KiB of %zu at most, the text %u px\n", ui_pool_peak(&draw_pool) >> 10,
           floor >> 10, (unsigned)MORK_UI_MAX_TEXT_PX);
}

int main(int argc, char **argv)
{
    if (!core_agrees()) {
        return 1;
    }
    if (!utf8_arguments(&argc, &argv)) {
        fprintf(stderr, "the arguments are not text\n");
        return 2;
    }
    constexpr int FIRST_CASE = 6;
    if (argc < FIRST_CASE) {
        fprintf(stderr,
                "usage: %s <content dir> <crosshair-off dir> <crosshair-shape dir> <window-colours dir> "
                "<Luau's Compiler/src/Builtins.cpp> <case.luau>...\n",
                argv[0]);
        return 2;
    }
    uint64_t start = now_ms(); /* wall: report */
    test_block_sizes();
    test_pool();
    test_triple_buffer();
    if (!load_base(argv[1])) {
        return 1;
    }
    rig_heap = block_alloc(base.script_heap_bytes, 64);
    if (rig_heap == nullptr || !imgui_open(base.draw_heap_bytes, base.look.text)) {
        fprintf(stderr, "ui-test: no memory for the tests' heaps\n");
        return 1;
    }
    test_tree();
    test_toggle();
    test_base_devtools();
    test_globals();
    test_builtins(argv[5]);
    test_types(argv[1]);
    test_ended_visit_stage();
    test_session_visit_stage();
    test_view_notice();
    test_view_settings_model();
    test_view_settings_notice();
    test_view_settings_intent();
    test_base_view_settings();
    test_base_mod();
    test_devtools_panel_keys();
    test_input_gate();
    for (int i = FIRST_CASE; i < argc; i++) {
        run_case(argv[i]);
    }
    test_screen_text_backing();
    test_crosshair(argv[2], argv[3]);
    test_window_colours(argv[4]);
    test_no_allocation_after_start();
    test_draw_heap_floor();
    char more[LINE_BYTES];
    /* wall: report */
    snprintf(more, sizeof more, ", %d cases, %llu ms", argc - FIRST_CASE, (unsigned long long)(now_ms() - start));
    return check_summary("ui-test", more);
}
