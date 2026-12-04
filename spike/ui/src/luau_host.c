#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <threads.h>

#include "clocks.h"
#include "lua.h"
#include "luacode.h"
#include "luau_env.h"
#include "lualib.h"
#include "script_host.h"
#include "script_pool.h"
#include "script_support.h"
#include "ui_tree.h"
#include "value_text_luau.h"
#include "view_model_luau.h"

// What a protected call of the host gives the builder and the handlers to push onto: the stack
// of a C function holds 20 slots, and a build keeps a few per level of a tree.
enum { HOST_STACK_SLOTS = 4096 };

// Where another thread's interrupt lands. Luau's own callback pointer is documented as safe to set
// from another thread, but it is a plain write that ThreadSanitizer rightly reports, so the VM
// keeps one permanent callback and the watchdog raises this flag for it to find.
struct ScriptInterrupt {
    atomic_bool requested;
};

// One host per thread, as the UI thread of a client runs one script.
static thread_local struct {
    ScriptHostConfig config;
    char *source;                  // the script's text, C-allocated so a VM reset cannot lose it
    size_t source_length;
    struct timespec version;       // the file's mtime when last loaded or parked
    struct ScriptInterrupt interrupt;
    // Valid while the VM runs; cleared with it.
    lua_State *L;
    int ui;                        // registry references to what the host holds across frames
    int captures;                  // the last frame's capture table: what its targets' events act on
    int view_model;                // the script's view of the model at `view_revision`
    uint64_t view_revision;
    UiTreeBuilder builder;         // its targets point into the tree
    const char *interrupted_in;    // the call an interrupt stopped this frame; the rest are skipped
    bool interrupt_taken;          // the interrupt callback raised its error, which no call has reported yet
    bool parked;                   // stopped until the file changes
    bool reset_due;                // stopped by a limit; the VM is reset at the next settle
    char error[1024];
} host;

// Records a failure; prints it once rather than every frame.
#define fail(...) script_report(host.error, sizeof host.error, __VA_ARGS__)

static size_t kib_rounded_up(size_t bytes) {
    return (bytes + 1023) >> 10;
}

// --- the VM's memory and interrupts -----------------------------------------------------------

// A refused allocation makes Luau raise its out-of-memory error and keep its state, so a script
// that fills the pool stops cleanly.
static void *pool_allocate(void *user, void *ptr, size_t old_size, size_t new_size) {
    (void)user;
    (void)old_size;
    if (new_size == 0) {
        script_pool_free(ptr);
        return NULL;
    }
    return ptr ? script_pool_try_realloc(ptr, new_size) : script_pool_try_malloc(new_size);
}

// Raises the watchdog's error in the script, where it cannot be caught, as pcall is not in its
// environment. The garbage collector also calls the interrupt, in its own phases, where nothing
// may be raised: it waits for the next safe point of the script.
static void on_interrupt(lua_State *L, int gc) {
    // The callback runs at every call and loop back-edge, so the common case is one plain load.
    if (gc >= 0 || !atomic_load_explicit(&host.interrupt.requested, memory_order_relaxed)) return;
    if (!atomic_exchange(&host.interrupt.requested, false)) return;
    host.interrupt_taken = true;
    luaL_error(L, "interrupted");
}

ScriptInterrupt *script_host_interrupt_handle(void) {
    return &host.interrupt;
}

void script_host_interrupt(ScriptInterrupt *handle) {
    atomic_store(&handle->requested, true);
}

void script_host_phase_begins(void) {
    atomic_store(&host.interrupt.requested, false);
    host.interrupt_taken = false;
}

// --- VM lifecycle -----------------------------------------------------------------------------

// Must fit the pool; it runs unguarded, so a pool too small for an empty VM aborts.
static void vm_start(void) {
    host.L = lua_newstate(pool_allocate, NULL);
    if (!host.L) {
        fprintf(stderr, "script host: the script pool is too small for an empty VM\n");
        abort();
    }
    ui_L = host.L;
    luau_env_install(host.L);
    uv_bind_keys();
    lua_callbacks(host.L)->interrupt = on_interrupt;
}

// The VM lives wholly in the pool, so a reset frees it by resetting the pool, however broken it is.
static void vm_discard(void) {
    script_pool_reset();
    host.L = NULL;
    ui_L = NULL;
    host.ui = host.captures = host.view_model = LUA_NOREF;
    host.view_revision = 0;
    host.interrupted_in = NULL;
    host.interrupt_taken = false;
    ui_tree_forget_targets(&host.builder);
}

// Parks the script and leaves the VM for the next settle to reset.
static void stop(void) {
    host.reset_due = true;
    host.parked = true;
}

static void stop_exhausted(const char *what) {
    fail("%s exhausted the %zu MiB of script memory; stopped until %s changes", what, script_pool_capacity() >> 20,
         host.config.script_path);
    stop();
}

void script_host_settle(void) {
    if (!host.reset_due) return;
    vm_discard();
    vm_start();
    host.reset_due = false;
}

typedef struct ErrorText {
    char *out;
    size_t size;
} ErrorText;

static int error_text_call(lua_State *L) {
    ErrorText *text = lua_tolightuserdata(L, 2);
    value_text_luau(L, 1, text->out, text->size);
    return 0;
}

// Writes the error on top of the stack as text. Printing it asks the VM for stack room, which can
// be refused, so it runs as a protected call and gives up with a note.
static void error_text(char *out, size_t size) {
    ErrorText text = {.out = out, .size = size};
    lua_pushcfunction(host.L, error_text_call, "errortext");
    lua_pushvalue(host.L, -2);
    lua_pushlightuserdata(host.L, &text);
    if (lua_pcall(host.L, 2, 0, 0) != LUA_OK) {
        lua_pop(host.L, 1);
        snprintf(out, size, "an error too big to print");
    }
}

// What the call that ended with `status` and left its error on the stack means; false always. An
// interrupt is for the caller to report, as it knows the caller's phase.
static bool report_failure(const char *what, int status) {
    if (status == LUA_ERRMEM) {
        stop_exhausted(what);
    } else if (host.interrupt_taken) {
        host.interrupt_taken = false;
        host.interrupted_in = what;
    } else {
        char text[256];
        error_text(text, sizeof text);
        fail("%s raised %s", what, text);
    }
    lua_pop(host.L, 1);
    return false;
}

// Calls the function under `argc` arguments on the stack, leaving its one result; false when it
// raised, ran out of memory or was stopped.
static bool call_script(const char *what, int argc) {
    int status = lua_pcall(host.L, argc, 1, 0);
    return status == LUA_OK || report_failure(what, status);
}

// Runs `function` as a C function of the VM, so that what it allocates in the script's memory and
// cannot is raised as an error that unwinds to here; false then, the reason reported.
static bool run_protected(const char *what, lua_CFunction function, void *argument) {
    int status = lua_cpcall(host.L, function, argument);
    return status == LUA_OK || report_failure(what, status);
}

// Collects, then stops the script if what it keeps is over the soft limit. The collection runs
// between calls, so it counts only what the script keeps, not a call's temporaries.
static void collect_and_check(const char *what) {
    lua_gc(host.L, LUA_GCCOLLECT, 0);
    size_t live = script_pool_live();
    if (live <= host.config.soft_limit) return;
    fail("%s keeps %zu KiB after collecting, over the %zu KiB limit; stopped until %s changes", what,
         kib_rounded_up(live), host.config.soft_limit >> 10, host.config.script_path);
    stop();
}

// --- loading ----------------------------------------------------------------------------------

bool script_host_script_changed(struct timespec *mtime) {
    if (!script_file_mtime(host.config.script_path, mtime)) {
        if (host.ui == LUA_NOREF) fail("cannot read %s", host.config.script_path);
        return false;
    }
    return !script_same_version(*mtime, host.version);
}

// What the protected load of a script is given, and what it finds.
typedef struct LoadCall {
    const char *chunk_name;
    const char *bytecode;
    size_t size;
    bool defines_ui;     // the script returned a table holding a function `ui`, now referenced
    bool does_not_load;  // the script's text is not a Luau program; the stack holds why
} LoadCall;

// Loads the compiled script and runs its top level, which returns {ui = function (vm) ... end}.
// All of it can run out of memory, or be stopped, so all of it is behind one protected call. The
// result is read raw: a script's table may carry a metatable whose __index raises.
static int load_call(lua_State *L) {
    LoadCall *call = lua_tolightuserdata(L, 1);
    if (!lua_checkstack(L, HOST_STACK_SLOTS)) luaL_error(L, "no stack");
    if (luau_load(L, call->chunk_name, call->bytecode, call->size, 0) != LUA_OK) {
        call->does_not_load = true;
        lua_error(L);
    }
    lua_call(L, 0, 1);
    if (lua_type(L, -1) != LUA_TTABLE) return 0;
    lua_rawgetfield(L, -1, "ui");
    if (lua_isLfunction(L, -1)) {
        host.ui = lua_ref(L, -1);
        call->defines_ui = true;
    }
    return 0;
}

// Runs the script's top level; false, with the reason reported, when it does not load or run, or
// does not define `ui`.
static bool load_script(void) {
    free(host.source);
    host.source = NULL;
    if (!script_read_source(host.config.script_path, host.config.max_source_bytes, &host.source, &host.source_length,
                            host.error, sizeof host.error)) {
        return false;
    }
    char chunk_name[512];
    snprintf(chunk_name, sizeof chunk_name, "=%s", host.config.script_path);
    size_t size;
    char *bytecode = luau_compile(host.source, host.source_length, luau_env_compile_options(), &size);
    LoadCall call = {.chunk_name = chunk_name, .bytecode = bytecode, .size = size};
    int status = lua_cpcall(host.L, load_call, &call);
    free(bytecode);
    if (status == LUA_OK) {
        if (!call.defines_ui) fail("%s returns no table with a function `ui`", host.config.script_path);
        return call.defines_ui;
    }
    if (call.does_not_load && status != LUA_ERRMEM) {
        fail("%s", lua_tostring(host.L, -1));
        lua_pop(host.L, 1);
        return false;
    }
    return report_failure("loading", status);
}

void script_host_fresh_vm(void) {
    host.reset_due = true;
    script_host_settle();
}

void script_host_load(struct timespec mtime) {
    host.version = mtime;
    host.error[0] = '\0';
    host.parked = false;
    if (load_script()) {
        if (!host.reset_due) collect_and_check("loading");
    } else if (!host.reset_due) {
        host.parked = true;
    }
}

void script_host_park(struct timespec mtime, const char *why) {
    host.version = mtime;
    host.parked = true;
    fail("%s", why);
}

void script_host_overran(const char *what, double cpu_ms) {
    // A limit that stopped the script before the interrupt landed is the better explanation.
    if (!host.reset_due) {
        // The call the interrupt landed in names it better than the caller's phase does.
        fail("%s was interrupted after %.0f ms of CPU, past its budget; stopped until %s changes",
             host.interrupted_in ? host.interrupted_in : what, cpu_ms, host.config.script_path);
    }
    host.interrupted_in = NULL;
    stop();
}

// --- the frame --------------------------------------------------------------------------------

// Pushes the script's view of the model, made again only when the model changed, as most frames
// show the same one.
static void push_view_model(const ViewModel *vm) {
    if (host.view_model == LUA_NOREF || host.view_revision != vm->revision) {
        view_model_luau_push(host.L, vm);
        int fresh = lua_ref(host.L, -1);
        lua_pop(host.L, 1);
        if (host.view_model != LUA_NOREF) lua_unref(host.L, host.view_model);
        host.view_model = fresh;
        host.view_revision = vm->revision;
    }
    lua_getref(host.L, host.view_model);
}

typedef struct FrameCall {
    const ViewModel *vm;
    DrawList *list;
    ScriptHostTimes *times;
    bool built;
} FrameCall;

static int frame_call(lua_State *L) {
    FrameCall *call = lua_tolightuserdata(L, 1);
    if (!lua_checkstack(L, HOST_STACK_SLOTS)) luaL_error(L, "no stack");
    int64_t start = clock_thread_cpu_ns();
    lua_getref(L, host.ui);
    push_view_model(call->vm);
    int64_t viewed = clock_thread_cpu_ns();
    call->times->view_model_ns = viewed - start;
    bool called = call_script("`ui`", 1);
    int64_t ended = clock_thread_cpu_ns();
    call->times->call_ns = ended - viewed;
    if (!called) return 0;

    int tree = lua_gettop(L);
    lua_createtable(L, 16, 0);
    ui_capture = lua_gettop(L);
    ui_captured = 0;
    ui_tree_build(&host.builder, tree, call->list);
    int captures = lua_ref(L, ui_capture);
    if (host.captures != LUA_NOREF) lua_unref(L, host.captures);
    host.captures = captures;
    host.error[0] = '\0';
    call->list->view_time = call->vm->time;
    call->times->build_ns = clock_thread_cpu_ns() - ended;
    call->built = true;
    return 0;
}

bool script_host_runnable(void) {
    return !host.parked && !host.reset_due && !host.interrupted_in && host.ui != LUA_NOREF;
}

bool script_host_frame(const ViewModel *vm, DrawList *list, ScriptHostTimes *times) {
    *times = (ScriptHostTimes){0};
    if (!script_host_runnable()) return false;
    FrameCall call = {.vm = vm, .list = list, .times = times};
    return run_protected("`ui`", frame_call, &call) && call.built;
}

void script_host_end_frame(void) {
    if (!host.reset_due) collect_and_check("`ui`");
}

// --- events -----------------------------------------------------------------------------------

// Where a drop lands, as onDrop's second argument: {count = n}, and in a grid x, y and rotated.
static void push_drop(const UiDrop *drop) {
    lua_State *L = host.L;
    bool in_grid = drop->place == UI_DROP_IN_GRID;
    lua_createtable(L, 0, in_grid ? 4 : 1);
    lua_pushinteger(L, drop->count);
    lua_setfield(L, -2, "count");
    if (in_grid) {
        lua_pushinteger(L, drop->x);
        lua_setfield(L, -2, "x");
        lua_pushinteger(L, drop->y);
        lua_setfield(L, -2, "y");
        lua_pushboolean(L, drop->rotated);
        lua_setfield(L, -2, "rotated");
    }
}

// Ends a handler's scope: when it `called`, leaves its result alone above what the scope began
// with; else leaves nothing. Returns `called`.
static bool keep_only_result(UiScope scope, bool called) {
    if (called) {
        lua_replace(host.L, scope + 1);
        lua_settop(host.L, scope + 1);
    } else {
        uv_unscope(scope);
    }
    return called;
}

// Whether the function on top takes a second argument.
static bool takes_where(void) {
    lua_Debug info;
    return lua_getinfo(host.L, -1, "a", &info) && (info.nparams >= 2 || info.isvararg);
}

// Pushes what onDrop returns for the drop, called with the dragged item's `drag` and with where it
// lands when it takes a second argument; false, nothing pushed, when it emits nothing.
static bool call_on_drop(const UiTarget *target, const UiTarget *source, const UiDrop *drop) {
    lua_State *L = host.L;
    UiScope scope = uv_scope();
    UiValue callback = uv_kept(target->on_drop);
    UiValue drag = uv_kept(source->drag);
    bool called = false;
    if (uv_is_function(callback) && !uv_is_nil(drag)) {
        lua_pushvalue(L, callback);
        bool where = takes_where();
        lua_pushvalue(L, drag);
        if (where) push_drop(drop);
        called = call_script(":onDrop", where ? 2 : 1);
    }
    return keep_only_result(scope, called);
}

// Pushes what onChange returns for the input's new text.
static bool call_on_change(const UiTarget *input, const char *text) {
    lua_State *L = host.L;
    UiScope scope = uv_scope();
    UiValue callback = uv_kept(input->on_change);
    bool called = false;
    if (uv_is_function(callback)) {
        lua_pushvalue(L, callback);
        lua_pushstring(L, text);
        called = call_script(":onChange", 1);
    }
    return keep_only_result(scope, called);
}

// Pushes the value the event makes the node emit; false, nothing pushed, when it emits nothing.
static bool push_emitted(const UiEvent *event) {
    const UiTarget *node = ui_tree_target(&host.builder, event->id);
    if (!node) return false;
    switch (event->kind) {
    case UI_EVENT_CLICK: uv_kept(node->on_click); return true;
    case UI_EVENT_DOUBLE_CLICK: uv_kept(node->on_double_click); return true;
    case UI_EVENT_DROP: {
        const UiTarget *target = ui_tree_target(&host.builder, event->target);
        return target && call_on_drop(target, node, &event->drop);
    }
    case UI_EVENT_CHANGE: return call_on_change(node, event->text);
    }
    return false;
}

typedef struct InputCall {
    const UiEvent *event;
    Emitted *out;
    bool emitted;
} InputCall;

static int input_call(lua_State *L) {
    InputCall *call = lua_tolightuserdata(L, 1);
    if (!lua_checkstack(L, HOST_STACK_SLOTS)) luaL_error(L, "no stack");
    if (host.captures == LUA_NOREF) return 0;
    lua_getref(L, host.captures);
    ui_capture = lua_gettop(L);
    if (!push_emitted(call->event) || lua_isnil(L, -1)) return 0;
    value_text_luau(L, -1, call->out->text, sizeof call->out->text);
    call->out->understood = intent_read_luau(L, -1, &call->out->intent);
    call->emitted = true;
    return 0;
}

bool script_host_input(const UiEvent *event, Emitted *out) {
    if (!script_host_runnable()) return false;
    InputCall call = {.event = event, .out = out};
    return run_protected(event->kind == UI_EVENT_DROP ? ":onDrop" : ":onChange", input_call, &call) && call.emitted;
}

// --- setup ------------------------------------------------------------------------------------

void script_host_init(const ScriptHostConfig *config) {
    host.config = *config;
    host.ui = host.captures = host.view_model = LUA_NOREF;
    script_pool_init(config->block, config->block_size, 0);
    vm_start();
}

void script_host_shutdown(void) {
    free(host.source);
    host.source = NULL;
}

const char *script_host_error(void) {
    return host.error;
}

size_t script_host_heap_live(void) {
    return script_pool_live();
}
