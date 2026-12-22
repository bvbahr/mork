#include "ui_script.h"

#include <stdarg.h>
#include <stdio.h>
#include <string.h>

#include "luau_env.h"

/* The stack slots a protected call makes sure of: a C function starts with 20, and a build keeps a
   few per level of a tree. */
constexpr int HOST_STACK_SLOTS = 1024;
/* The chunk name of a script, as Luau's messages prefix it: "=" and the script's name. */
constexpr size_t CHUNK_NAME_BYTES = 160;

static void fail(UiScript *script, const char *format, ...)
{
    va_list args;
    va_start(args, format);
    vsnprintf(script->error, sizeof script->error, format, args);
    va_end(args);
}

static size_t kib_rounded_up(size_t bytes)
{
    return (bytes + 1023) >> 10;
}

/* --- interrupts ------------------------------------------------------------------------------ */

/* Raises the supervisor's error in the script, where nothing catches it, as pcall is not among its
   globals. The garbage collector calls this too, in its own steps, where nothing may be raised: it
   waits for the script's next safe point. The callback runs at every call and loop back-edge, so
   its common case is one relaxed load. */
static void on_interrupt(lua_State *L, int gc)
{
    UiScript *script = lua_callbacks(L)->userdata;
    if (gc >= 0 || !atomic_load_explicit(&script->interrupt_requested, memory_order_relaxed)) {
        return;
    }
    if (!atomic_exchange(&script->interrupt_requested, false)) {
        return;
    }
    script->interrupt_taken = true;
    luaL_error(L, "interrupted");
}

void ui_script_interrupt(UiScript *script)
{
    atomic_store(&script->interrupt_requested, true);
}

void ui_script_phase_begins(UiScript *script)
{
    atomic_store(&script->interrupt_requested, false);
    script->interrupt_taken = false;
}

/* --- failures -------------------------------------------------------------------------------- */

static void stop(UiScript *script)
{
    script->stopped = true;
}

/* Says what the protected call of `what` that ended with `status` left on the stack, and pops it.
   An interrupt is the supervisor's to report, as it knows the time it took. */
static void report_failure(UiScript *script, const char *what, int status)
{
    lua_State *L = script->L;
    if (status == LUA_ERRMEM) {
        fail(script, "%s ran out of the %zu KiB of script memory; the UI script is stopped", what,
             script->pool.bytes >> 10);
        stop(script);
    } else if (script->interrupt_taken) {
        script->interrupt_taken = false;
        script->interrupted_in = what;
    } else if (lua_type(L, -1) == LUA_TSTRING) {
        /* Luau's messages name the script and line already. */
        fail(script, "%s", lua_tostring(L, -1));
    } else {
        fail(script, "%s raised a %s", what, lua_typename(L, lua_type(L, -1)));
    }
    lua_pop(L, 1);
}

/* Runs `function` with `argument` as a C function of the VM, so that whatever it raises, out of
   memory included, unwinds to here; false then, the reason reported. */
static bool run_protected(UiScript *script, const char *what, lua_CFunction function, void *argument)
{
    int status = lua_cpcall(script->L, function, argument);
    if (status != LUA_OK) {
        report_failure(script, what, status);
    }
    return status == LUA_OK;
}

/* --- start ----------------------------------------------------------------------------------- */

/* Split translations once, without giving scripts a string library. The template itself
   indexes its parts, so a missing id needs no entry and inserted values are never parsed. */
static void add_pattern(lua_State *L, const char *words)
{
    const char *part = words;
    const char *slot = strstr(part, "{}");
    if (slot == nullptr) {
        return;
    }
    lua_newtable(L);
    int index = 1;
    do {
        lua_pushlstring(L, part, (size_t)(slot - part));
        lua_rawseti(L, -2, index++);
        part = slot + 2;
        slot = strstr(part, "{}");
    } while (slot != nullptr);
    lua_pushstring(L, part);
    lua_rawseti(L, -2, index);
    lua_setreadonly(L, -1, 1);
    lua_rawsetfield(L, -2, words);
}

static int install_call(lua_State *L)
{
    UiScript *script = lua_tolightuserdata(L, 1);
    luau_env_install(L, script->config.extra_globals);
    /* The script gets data, not a new global or a way to call out of the VM. */
    lua_newtable(L); /* translations */
    lua_newtable(L); /* patterns */
    const char *id = script->config.translations;
    while (*id != '\0') {
        const char *words = id + strlen(id) + 1;
        lua_pushstring(L, words);
        lua_rawsetfield(L, -3, id);
        add_pattern(L, words);
        id = words + strlen(words) + 1;
    }
    lua_setreadonly(L, -1, 1);
    script->patterns = lua_ref(L, -1);
    lua_pop(L, 1);
    lua_setreadonly(L, -1, 1);
    script->translations = lua_ref(L, -1);
    script->config.translations = nullptr;
    return 0;
}

bool ui_script_init(UiScript *script, void *heap, size_t heap_bytes, const UiScriptConfig *config)
{
    *script = (UiScript){ .config = *config, .ui = LUA_NOREF, .view = LUA_NOREF };
    atomic_init(&script->interrupt_requested, false);
    if (!ui_pool_init(&script->pool, heap, heap_bytes)) {
        fail(script, "a script heap of %zu KiB is too small for a pool", heap_bytes >> 10);
        return false;
    }
    script->L = lua_newstate(ui_pool_luau_alloc, &script->pool);
    if (script->L == nullptr) {
        fail(script, "a script heap of %zu KiB is too small for an empty VM", heap_bytes >> 10);
        return false;
    }
    lua_callbacks(script->L)->userdata = script;
    lua_callbacks(script->L)->interrupt = on_interrupt;
    if (!run_protected(script, "setting up the VM", install_call, script)) {
        stop(script);
        return false;
    }
    return true;
}

/* --- loading --------------------------------------------------------------------------------- */

typedef struct LoadCall {
    UiScript *script;
    bool defines_ui;
} LoadCall;

/* Loads the script and runs its top level, which returns {ui = function(view) ... end}, read raw:
   a script's table may carry a metatable whose __index raises. */
static int load_call(lua_State *L)
{
    LoadCall *call = lua_tolightuserdata(L, 1);
    UiScript *script = call->script;
    if (!lua_checkstack(L, HOST_STACK_SLOTS)) {
        luaL_error(L, "no stack");
    }
    char chunk_name[CHUNK_NAME_BYTES];
    snprintf(chunk_name, sizeof chunk_name, "=%s", script->config.name);
    /* What does not compile loads as an error saying why. */
    if (luau_load(L, chunk_name, script->config.bytecode, script->config.bytecode_bytes, 0) != 0) {
        lua_error(L);
    }
    lua_getref(L, script->translations);
    lua_unref(L, script->translations);
    lua_getref(L, script->patterns);
    lua_unref(L, script->patterns);
    lua_call(L, 2, 1);
    if (lua_type(L, -1) == LUA_TTABLE && lua_rawgetfield(L, -1, "ui") == LUA_TFUNCTION && lua_isLfunction(L, -1)) {
        script->ui = lua_ref(L, -1);
        call->defines_ui = true;
    }
    return 0;
}

void ui_script_load(UiScript *script)
{
    if (script->stopped) {
        return;
    }
    LoadCall call = { .script = script };
    if (!run_protected(script, "loading", load_call, &call)) {
        return;
    }
    if (!call.defines_ui) {
        fail(script, "%s returns no table with a function `ui`; the UI script is stopped", script->config.name);
        stop(script);
        return;
    }
    ui_script_end_frame(script);
}

void ui_script_overran(UiScript *script, const char *what, double cpu_ms)
{
    /* A limit that stopped the script before the interrupt landed is the better explanation, and
       the call the interrupt landed in names it better than the caller's phase. */
    if (!script->stopped) {
        fail(script, "%s was interrupted after %.0f ms of CPU, past its budget; the UI script is stopped",
             script->interrupted_in != nullptr ? script->interrupted_in : what, cpu_ms);
    }
    script->interrupted_in = nullptr;
    stop(script);
}

/* --- the frame ------------------------------------------------------------------------------- */

static void set_string(lua_State *L, const char *field, const char *value)
{
    lua_pushstring(L, value);
    lua_setfield(L, -2, field);
}

static void set_boolean(lua_State *L, const char *field, bool value)
{
    lua_pushboolean(L, value);
    lua_setfield(L, -2, field);
}

/* Pushes the open devtools panel's view, read-only: its tools, in order. */
static void push_devtools(lua_State *L, const UiDevtools *devtools)
{
    lua_createtable(L, 0, 1);
    lua_createtable(L, (int)devtools->tool_count, 0);
    for (uint32_t i = 0; i < devtools->tool_count; i++) {
        const UiTool *tool = &devtools->tools[i];
        lua_createtable(L, 0, 6);
        set_string(L, "id", tool->id);
        set_string(L, "words", tool->words);
        set_string(L, "key", tool->key);
        set_boolean(L, "on", tool->on);
        set_boolean(L, "usable", tool->admission == MorkModeAdmission_Admitted);
        if (tool->admission != MorkModeAdmission_Admitted) {
            set_string(L, "denied", UI_DENIAL_NAMES[tool->admission]);
        }
        lua_setreadonly(L, -1, 1);
        lua_rawseti(L, -2, (int)i + 1);
    }
    lua_setreadonly(L, -1, 1);
    lua_setfield(L, -2, "tools");
    lua_setreadonly(L, -1, 1);
}

static void push_view_notice(lua_State *L, const UiViewModel *view)
{
    lua_createtable(L, 0, 3);
    set_string(L, "cause", UI_VIEW_CAUSE_NAMES[view->notice]);
    lua_pushnumber(L, (double)view->seen_horizontal_m);
    lua_setfield(L, -2, "horizontal");
    lua_pushnumber(L, (double)view->seen_vertical_m);
    lua_setfield(L, -2, "vertical");
    lua_setreadonly(L, -1, 1);
}

/* Pushes one list of the pane's offers as the table at the top of the stack's `field`. */
static void set_offers(lua_State *L, const char *field, const UiViewOffer *offers, uint32_t count,
                       const char *const names[2], bool says_why)
{
    lua_createtable(L, (int)count, 0);
    for (uint32_t i = 0; i < count; i++) {
        const UiViewOffer *offer = &offers[i];
        lua_createtable(L, 0, 6);
        for (int value = 0; value < 2 && names[value] != nullptr; value++) {
            lua_pushnumber(L, (double)offer->metres[value]);
            lua_setfield(L, -2, names[value]);
        }
        set_boolean(L, "on", offer->on);
        if (says_why) {
            set_boolean(L, "usable", offer->usable);
            set_boolean(L, "rejoins", offer->rejoins);
            if (!offer->usable) {
                set_string(L, "why", UI_VIEW_CAUSE_NAMES[offer->why]);
            }
        }
        lua_setreadonly(L, -1, 1);
        lua_rawseti(L, -2, (int)i + 1);
    }
    lua_setreadonly(L, -1, 1);
    lua_setfield(L, -2, field);
}

static void push_view_settings(lua_State *L, const UiViewSettings *pane)
{
    static const char *const DISTANCE[2] = { "horizontal", "vertical" };
    static const char *const COARSE[2] = { "near", "far" };
    static const char *const FOG[2] = { "from", nullptr };
    lua_createtable(L, 0, 4);
    set_offers(L, "distances", pane->distances, pane->distance_count, DISTANCE, true);
    set_offers(L, "coarse", pane->coarse, pane->coarse_count, COARSE, false);
    set_offers(L, "fog", pane->fog, pane->fog_count, FOG, false);
    set_boolean(L, "rejoinOwed", pane->rejoin_owed);
    lua_setreadonly(L, -1, 1);
}

static void push_settings_notice(lua_State *L, const UiViewModel *view)
{
    lua_createtable(L, 0, 2);
    set_string(L, "cause", UI_SETTINGS_TROUBLE_NAMES[view->settings_trouble]);
    set_string(L, "why", view->settings_why);
    lua_setreadonly(L, -1, 1);
}

/* Pushes the script's view of the model, made again only when the model changed. */
static void push_view(UiScript *script, const UiViewModel *view)
{
    lua_State *L = script->L;
    if (script->view == LUA_NOREF || script->view_revision != view->revision) {
        lua_createtable(L, 0, 16);
        set_string(L, "stage", UI_STAGE_NAMES[view->stage]);
        set_string(L, "address", view->address);
        if (view->stage == UI_STAGE_DECLINED) {
            set_string(L, "decline", UI_DECLINE_NAMES[view->decline]);
            set_string(L, "reason", view->reason);
        }
        if (view->key[0] != '\0') {
            set_string(L, "key", view->key);
        }
        if (view->pinned[0] != '\0') {
            set_string(L, "pinned", view->pinned);
        }
        if (view->known_servers[0] != '\0') {
            set_string(L, "knownServers", view->known_servers);
        }
        if (view->stage == UI_STAGE_NOT_STARTED) {
            set_string(L, "startFailure", UI_START_FAILURE_NAMES[view->start_failure]);
            set_string(L, "startReason", view->start_reason);
        }
        if (view->player_folder[0] != '\0') {
            set_string(L, "playerFolder", view->player_folder);
        }
        if (view->start_result != MorkResult_Ok) {
            lua_pushnumber(L, (double)view->start_result);
            lua_setfield(L, -2, "startResult");
        }
        if (view->notice != MorkViewBound_Nothing) {
            push_view_notice(L, view);
            lua_setfield(L, -2, "viewNotice");
        }
        if (view->devtools.open) {
            push_devtools(L, &view->devtools);
            lua_setfield(L, -2, "devtools");
        }
        if (view->view_settings.open) {
            push_view_settings(L, &view->view_settings);
            lua_setfield(L, -2, "viewSettings");
        }
        if (view->settings_trouble != UI_SETTINGS_KEPT) {
            push_settings_notice(L, view);
            lua_setfield(L, -2, "settingsNotice");
        }
        if (view->rejoining) {
            set_boolean(L, "rejoining", true);
        }
        lua_pushnumber(L, (double)view->revision);
        lua_setfield(L, -2, "revision");
        lua_setreadonly(L, -1, 1);
        int fresh = lua_ref(L, -1);
        lua_pop(L, 1);
        if (script->view != LUA_NOREF) {
            lua_unref(L, script->view);
        }
        script->view = fresh;
        script->view_revision = view->revision;
    }
    lua_getref(L, script->view);
}

typedef struct FrameCall {
    UiScript *script;
    const UiViewModel *view;
    UiDrawList *list;
} FrameCall;

static int frame_call(lua_State *L)
{
    FrameCall *call = lua_tolightuserdata(L, 1);
    if (!lua_checkstack(L, HOST_STACK_SLOTS)) {
        luaL_error(L, "no stack");
    }
    lua_getref(L, call->script->ui);
    push_view(call->script, call->view);
    lua_call(L, 1, 1);
    ui_tree_build(&call->script->builder, L, lua_gettop(L), call->view, call->list);
    return 0;
}

bool ui_script_runnable(const UiScript *script)
{
    return !script->stopped && script->interrupted_in == nullptr && script->ui != LUA_NOREF;
}

bool ui_script_frame(UiScript *script, const UiViewModel *view, UiDrawList *list)
{
    if (!ui_script_runnable(script)) {
        return false;
    }
    FrameCall call = { .script = script, .view = view, .list = list };
    if (!run_protected(script, "`ui`", frame_call, &call)) {
        return false;
    }
    script->error[0] = '\0';
    return true;
}

/* The collection runs between calls, so it counts only what the script keeps, not a call's
   temporaries. */
void ui_script_end_frame(UiScript *script)
{
    if (script->stopped) {
        return;
    }
    lua_gc(script->L, LUA_GCCOLLECT, 0);
    size_t live = ui_pool_live(&script->pool);
    if (live > script->config.keeps_bytes) {
        fail(script, "%s keeps %zu KiB after collecting, over the %zu KiB it may; the UI script is stopped",
             script->config.name, kib_rounded_up(live), script->config.keeps_bytes >> 10);
        stop(script);
    }
}

const char *ui_script_error(const UiScript *script)
{
    return script->error;
}
