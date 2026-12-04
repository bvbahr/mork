// st_mtim, for reloading on a change finer than a second; strnlen.
#define _POSIX_C_SOURCE 200809L

#include "script_host.h"

#include <setjmp.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <threads.h>

#include "clocks.h"
#include "janet.h"
#include "janet_env.h"
#include "script_pool.h"
#include "ui_tree.h"
#include "value_text.h"
#include "view_model_janet.h"

// Room for the snapshot of a VM before janet_init, which every reset restores.
enum { PINNED_BYTES = 64 * 1024 };

// One host per thread, as Janet keeps one VM per thread.
static thread_local struct {
    ScriptHostConfig config;
    char *source;                  // the script's text, C-allocated so a VM reset cannot lose it
    struct timespec version;       // the file's mtime when last loaded or parked
    JanetVM *pristine;
    // Valid while the VM runs; cleared with it.
    JanetTable *whitelist;
    JanetTable *env;
    JanetFunction *ui;
    JanetFiber *fiber;             // reused for every call to `ui`, rooted
    Janet tree;                    // the last frame's tree, rooted until the next one replaces it
    bool has_tree;
    Janet view_model;              // the script's view of the model at `view_revision`, rooted
    uint64_t view_revision;
    bool has_view_model;
    UiTreeBuilder builder;         // its targets point into the tree
    const char *interrupted_in;    // the call an interrupt stopped this frame; the rest are skipped
    bool parked;                   // stopped until the file changes
    bool reset_due;                // stopped by a limit; the VM is reset at the next settle
    bool reset_consistent;         // false once the pool ran out: that VM must not be touched
    jmp_buf unwind;                // where an exhausted pool unwinds to
    char error[1024];
} host;

// Records a failure; prints it once rather than every frame.
static void fail(const char *format, ...) {
    char message[sizeof host.error];
    va_list args;
    va_start(args, format);
    vsnprintf(message, sizeof message, format, args);
    va_end(args);
    if (strcmp(host.error, message) == 0) return;
    memcpy(host.error, message, sizeof message);
    fprintf(stderr, "ui script: %s\n", message);
}

static size_t kib_rounded_up(size_t bytes) {
    return (bytes + 1023) >> 10;
}

// --- VM lifecycle -----------------------------------------------------------------------------

// Must fit the pool; it runs unguarded, so a pool too small for an empty VM aborts.
static void vm_start(void) {
    janet_init();
    host.whitelist = janet_env_whitelist();
    uv_bind_keys();
    janet_sandbox(JANET_SANDBOX_ALL);
}

// `consistent` is false after the pool ran out: that VM is broken and must not be touched.
static void vm_discard(bool consistent) {
    if (consistent) janet_deinit();
    janet_vm_load(host.pristine);
    script_pool_reset();
    host.whitelist = NULL;
    host.env = NULL;
    host.ui = NULL;
    host.fiber = NULL;
    host.has_tree = false;
    host.has_view_model = false;
    host.interrupted_in = NULL;
    ui_tree_forget_targets(&host.builder);
}

// Parks the script and leaves the VM for the next settle to reset.
static void stop(bool consistent) {
    host.reset_consistent = (host.reset_due ? host.reset_consistent : true) && consistent;
    host.reset_due = true;
    host.parked = true;
}

static void stop_exhausted(const char *what) {
    script_pool_set_unwind(NULL);
    fail("%s exhausted the %zu MiB of script memory; stopped until %s changes", what,
         script_pool_capacity() >> 20, host.config.script_path);
    stop(false);
}

void script_host_settle(void) {
    if (!host.reset_due) return;
    vm_discard(host.reset_consistent);
    vm_start();
    host.reset_due = false;
}

static void report_raise(const char *what, Janet err) {
    char text[256];
    value_text(err, text, sizeof text);
    fail("%s raised %s", what, text);
}

// Collects, then stops the script if what it keeps is over the soft limit. The collection runs
// between calls, so it counts only what the script keeps, not a call's temporaries.
static void collect_and_check(const char *what) {
    janet_collect();
    size_t live = script_pool_live();
    if (live <= host.config.soft_limit) return;
    fail("%s keeps %zu KiB after collecting, over the %zu KiB limit; stopped until %s changes", what,
         kib_rounded_up(live), host.config.soft_limit >> 10, host.config.script_path);
    stop(true);
}

// --- loading ----------------------------------------------------------------------------------

bool script_host_script_changed(struct timespec *mtime) {
    struct stat info;
    if (stat(host.config.script_path, &info) != 0) {
        if (!host.ui) fail("cannot read %s", host.config.script_path);
        return false;
    }
    *mtime = info.st_mtim;
    return mtime->tv_sec != host.version.tv_sec || mtime->tv_nsec != host.version.tv_nsec;
}

static bool read_source(void) {
    free(host.source);
    host.source = NULL;
    FILE *file = fopen(host.config.script_path, "rb");
    if (!file) {
        fail("cannot read %s", host.config.script_path);
        return false;
    }
    long size = -1;
    if (fseek(file, 0, SEEK_END) == 0 && (size = ftell(file)) >= 0 && fseek(file, 0, SEEK_SET) == 0) {
        if ((size_t)size > host.config.max_source_bytes) {
            fail("%s is over the %zu KiB a script may be", host.config.script_path, host.config.max_source_bytes >> 10);
            fclose(file);
            return false;
        }
        host.source = malloc((size_t)size + 1);
        if (host.source && fread(host.source, 1, (size_t)size, file) == (size_t)size) {
            host.source[size] = '\0';
        } else {
            free(host.source);
            host.source = NULL;
        }
    }
    fclose(file);
    if (!host.source) fail("cannot read %s", host.config.script_path);
    return host.source != NULL;
}

// Compiles and runs one top-level form; false when loading must end. An interrupt is the
// caller's to report.
static bool run_form(Janet form) {
    JanetCompileResult compiled = janet_compile(form, host.env, janet_cstring(host.config.script_path));
    if (compiled.status != JANET_COMPILE_OK) {
        fail("%s:%d: %s", host.config.script_path, compiled.error_mapping.line, (const char *)compiled.error);
        return false;
    }
    JanetFiber *fiber = janet_fiber(janet_thunk(compiled.funcdef), 64, 0, NULL);
    fiber->env = host.env;
    Janet out;
    JanetSignal signal = janet_continue(fiber, janet_wrap_nil(), &out);
    if (signal != JANET_SIGNAL_OK && signal != JANET_SIGNAL_INTERRUPT) report_raise("loading", out);
    return signal == JANET_SIGNAL_OK;
}

// Runs the script's top level into a fresh environment.
static bool load_script(void) {
    if (!read_source()) return false;
    host.env = janet_env_for_script(host.whitelist);
    janet_gcroot(janet_wrap_table(host.env));
    JanetParser *parser = janet_abstract(&janet_parser_type, sizeof(JanetParser));
    janet_parser_init(parser);
    janet_gcroot(janet_wrap_abstract(parser));

    bool ok = true;
    for (const char *c = host.source; ok; c++) {
        if (*c) {
            janet_parser_consume(parser, (uint8_t)*c);
        } else {
            janet_parser_eof(parser);
        }
        while (ok && janet_parser_has_more(parser)) ok = run_form(janet_parser_produce(parser));
        if (janet_parser_status(parser) == JANET_PARSE_ERROR) {
            fail("%s: %s", host.config.script_path, janet_parser_error(parser));
            ok = false;
        }
        if (!*c) break;
    }
    janet_gcunroot(janet_wrap_abstract(parser));
    if (!ok) return false;

    Janet ui;
    if (janet_resolve(host.env, janet_csymbol("ui"), &ui) == JANET_BINDING_NONE || !janet_checktype(ui, JANET_FUNCTION)) {
        fail("%s defines no function `ui`", host.config.script_path);
        return false;
    }
    host.ui = janet_unwrap_function(ui);
    return true;
}

void script_host_fresh_vm(void) {
    if (!host.reset_due) {
        host.reset_due = true;
        host.reset_consistent = true;
    }
    script_host_settle();
}

void script_host_load(struct timespec mtime) {
    host.version = mtime;
    host.error[0] = '\0';
    host.parked = false;
    if (setjmp(host.unwind)) {
        stop_exhausted("loading");
        return;
    }
    script_pool_set_unwind(&host.unwind);
    if (load_script()) {
        collect_and_check("loading");
    } else {
        host.parked = true;
    }
    script_pool_set_unwind(NULL);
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
    stop(true);
}

// --- the frame --------------------------------------------------------------------------------

// Made again only when the model changed, as most frames show the same one.
static Janet view_model_value(const ViewModel *vm) {
    if (host.has_view_model && host.view_revision == vm->revision) return host.view_model;
    if (host.has_view_model) janet_gcunroot(host.view_model);
    host.view_model = view_model_janet(vm);
    janet_gcroot(host.view_model);
    host.view_revision = vm->revision;
    host.has_view_model = true;
    return host.view_model;
}

static bool call_ui(const ViewModel *vm, DrawList *list, ScriptHostTimes *times) {
    int64_t start = clock_thread_cpu_ns();
    Janet argv[1] = {view_model_value(vm)};
    int64_t viewed = clock_thread_cpu_ns();
    times->view_model_ns = viewed - start;
    if (!host.fiber) {
        host.fiber = janet_fiber(host.ui, 64, 1, argv);
        if (host.fiber) janet_gcroot(janet_wrap_fiber(host.fiber));
    } else if (!janet_fiber_reset(host.fiber, host.ui, 1, argv)) {
        host.fiber = NULL;
    }
    if (!host.fiber) {
        fail("`ui` must take one argument, the view model");
        return false;
    }
    host.fiber->env = host.env;

    Janet out;
    JanetSignal signal = janet_continue(host.fiber, janet_wrap_nil(), &out);
    int64_t called = clock_thread_cpu_ns();
    times->call_ns = called - viewed;
    if (signal == JANET_SIGNAL_INTERRUPT) {
        host.interrupted_in = "`ui`";
        return false;
    }
    if (signal != JANET_SIGNAL_OK) {
        report_raise("`ui`", out);
        return false;
    }

    if (host.has_tree) janet_gcunroot(host.tree);
    janet_gcroot(out);
    host.tree = out;
    host.has_tree = true;
    host.error[0] = '\0';
    ui_tree_build(&host.builder, out, list);
    list->view_time = vm->time;
    times->build_ns = clock_thread_cpu_ns() - called;
    return true;
}

bool script_host_runnable(void) {
    return !host.parked && !host.reset_due && !host.interrupted_in && host.ui;
}

bool script_host_frame(const ViewModel *vm, DrawList *list, ScriptHostTimes *times) {
    *times = (ScriptHostTimes){0};
    if (!script_host_runnable()) return false;
    if (setjmp(host.unwind)) {
        stop_exhausted("`ui`");
        return false;
    }
    script_pool_set_unwind(&host.unwind);
    bool ok = call_ui(vm, list, times);
    script_pool_set_unwind(NULL);
    return ok;
}

void script_host_end_frame(void) {
    if (host.reset_due) return;
    if (setjmp(host.unwind)) {
        stop_exhausted("collecting");
        return;
    }
    script_pool_set_unwind(&host.unwind);
    collect_and_check("`ui`");
    script_pool_set_unwind(NULL);
}

// Where a drop lands, as :on-drop's second argument: {:count n}, and in a grid :x :y :rotated.
static Janet drop_value(const UiDrop *drop) {
    bool in_grid = drop->place == UI_DROP_IN_GRID;
    JanetKV *fields = janet_struct_begin(in_grid ? 4 : 1);
    janet_struct_put(fields, janet_ckeywordv("count"), janet_wrap_integer(drop->count));
    if (in_grid) {
        janet_struct_put(fields, janet_ckeywordv("x"), janet_wrap_integer(drop->x));
        janet_struct_put(fields, janet_ckeywordv("y"), janet_wrap_integer(drop->y));
        janet_struct_put(fields, janet_ckeywordv("rotated"), janet_wrap_boolean(drop->rotated));
    }
    return janet_wrap_struct(janet_struct_end(fields));
}

// What a node's function `what` returns; false when it raised or was stopped.
static bool call_handler(const char *what, JanetFunction *function, int32_t argc, const Janet *argv, Janet *out) {
    JanetFiber *fiber = NULL;
    JanetSignal signal = janet_pcall(function, argc, argv, out, &fiber);
    if (signal == JANET_SIGNAL_INTERRUPT) {
        host.interrupted_in = what;
        return false;
    }
    if (signal != JANET_SIGNAL_OK) {
        report_raise(what, *out);
        return false;
    }
    return true;
}

// What :on-drop returns for the drop; false when it emits nothing. It is called with the dragged
// item's :drag, and with where it lands when it takes a second argument.
static bool call_on_drop(const UiTarget *target, const UiTarget *source, const UiDrop *drop, Janet *out) {
    Janet callback = uv_node_attr(target->node, ui_keys.on_drop);
    Janet drag = uv_node_attr(source->node, ui_keys.drag);
    if (!janet_checktype(callback, JANET_FUNCTION) || janet_checktype(drag, JANET_NIL)) return false;
    JanetFunction *on_drop = janet_unwrap_function(callback);
    bool takes_where = on_drop->def->max_arity >= 2 || (on_drop->def->flags & JANET_FUNCDEF_FLAG_VARARG);
    Janet argv[2] = {drag, takes_where ? drop_value(drop) : janet_wrap_nil()};
    return call_handler(":on-drop", on_drop, takes_where ? 2 : 1, argv, out);
}

// What :on-change returns for the input's new text.
static bool call_on_change(const UiTarget *input, const char *text, Janet *out) {
    Janet callback = uv_node_attr(input->node, ui_keys.on_change);
    if (!janet_checktype(callback, JANET_FUNCTION)) return false;
    Janet argv[1] = {janet_cstringv(text)};
    return call_handler(":on-change", janet_unwrap_function(callback), 1, argv, out);
}

// Calls the node's function for the event, guarded against the script running out of memory.
static bool called_value(const UiEvent *event, const UiTarget *node, Janet *value) {
    const UiTarget *target = event->kind == UI_EVENT_DROP ? ui_tree_target(&host.builder, event->target) : NULL;
    if (event->kind == UI_EVENT_DROP && !target) return false;
    const char *what = event->kind == UI_EVENT_DROP ? ":on-drop" : ":on-change";
    if (setjmp(host.unwind)) {
        stop_exhausted(what);
        return false;
    }
    script_pool_set_unwind(&host.unwind);
    bool called = event->kind == UI_EVENT_DROP ? call_on_drop(target, node, &event->drop, value)
                                               : call_on_change(node, event->text, value);
    script_pool_set_unwind(NULL);
    return called;
}

static bool emitted_value(const UiEvent *event, Janet *value) {
    const UiTarget *node = ui_tree_target(&host.builder, event->id);
    if (!node) return false;
    switch (event->kind) {
    case UI_EVENT_CLICK: *value = uv_node_attr(node->node, ui_keys.on_click); return true;
    case UI_EVENT_DOUBLE_CLICK: *value = uv_node_attr(node->node, ui_keys.on_double_click); return true;
    case UI_EVENT_DROP:
    case UI_EVENT_CHANGE: return called_value(event, node, value);
    }
    return false;
}

bool script_host_input(const UiEvent *event, Emitted *out) {
    Janet value;
    if (!script_host_runnable() || !emitted_value(event, &value) || janet_checktype(value, JANET_NIL)) return false;
    // Read before anything else can run and collect the unrooted value.
    value_text(value, out->text, sizeof out->text);
    out->understood = intent_read(value, &out->intent);
    return true;
}

// --- setup ------------------------------------------------------------------------------------

void script_host_init(const ScriptHostConfig *config) {
    host.config = *config;
    script_pool_init(config->block, config->block_size, PINNED_BYTES);
    script_pool_pinning(true);
    host.pristine = janet_vm_alloc();
    janet_vm_save(host.pristine);
    script_pool_pinning(false);
    vm_start();
}

ScriptInterrupt *script_host_interrupt_handle(void) {
    return (ScriptInterrupt *)janet_local_vm();
}

void script_host_interrupt(ScriptInterrupt *handle) {
    janet_interpreter_interrupt((JanetVM *)handle);
}

void script_host_shutdown(void) {
    if (!host.reset_due || host.reset_consistent) janet_deinit();
    free(host.source);
    host.source = NULL;
}

const char *script_host_error(void) {
    return host.error;
}

size_t script_host_heap_live(void) {
    return script_pool_live();
}
