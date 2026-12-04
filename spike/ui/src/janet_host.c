// st_mtim, for reloading on a change finer than a second.
#define _POSIX_C_SOURCE 200809L

#include "janet_host.h"

#include <setjmp.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>

#include "janet_env.h"
#include "script_pool.h"
#include "ui_tree.h"
#include "watchdog.h"

// Room for the snapshot of a VM before janet_init, which every reset restores.
enum { PINNED_BYTES = 64 * 1024 };

static struct {
    JanetHostConfig config;
    const char *script_path;
    char *source;                  // the script's text, C-allocated so a VM reset cannot lose it
    struct timespec loaded_mtime;
    JanetVM *pristine;
    // Valid while the VM runs; cleared with it.
    JanetTable *whitelist;
    JanetTable *env;
    JanetFunction *ui;
    JanetFiber *fiber;             // reused for every call to `ui`, rooted
    Janet tree;                    // the frame's tree, rooted until the frame ends
    bool has_tree;
    bool parked;                   // stopped until the file changes
    jmp_buf unwind;                // where an exhausted pool unwinds to
    char error[1024];
} host;

// Records a failure; returns whether it is new, printing it once rather than every frame.
static bool fail(const char *format, ...) {
    char message[sizeof host.error];
    va_list args;
    va_start(args, format);
    vsnprintf(message, sizeof message, format, args);
    va_end(args);
    if (strcmp(host.error, message) == 0) return false;
    memcpy(host.error, message, sizeof message);
    fprintf(stderr, "ui script: %s\n", message);
    return true;
}

static void interrupt_vm(void *vm) {
    janet_interpreter_interrupt(vm);
}

static void interrupt_on_soft_limit(void) {
    janet_interpreter_interrupt(NULL);
}

// --- VM lifecycle -----------------------------------------------------------------------------

// Must fit the pool; it runs unguarded, so a pool too small for an empty VM aborts.
static void vm_start(void) {
    janet_init();
    host.whitelist = janet_env_whitelist();
    ui_tree_bind_keys();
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
}

// Stops a script that overran: a fresh VM, and the script parked until its file changes.
static void stop(bool consistent) {
    script_pool_set_unwind(NULL);
    watchdog_disarm();
    vm_discard(consistent);
    vm_start();
    host.parked = true;
}

static void stop_exhausted(const char *what) {
    fail("%s exhausted the %zu MiB of script memory; stopped until %s changes", what,
         script_pool_capacity() >> 20, host.script_path);
    stop(false);
}

// After a call into the script: whether the watchdog or the memory limit stopped it. The
// watchdog is the authority, not the signal: a script may swallow its interrupt.
static bool stopped_by_limits(const char *what, double budget_ms, Janet *keep) {
    if (watchdog_disarm()) {
        janet_interpreter_interrupt_handled(NULL);
        fail("%s ran past its %.0f ms budget; stopped until %s changes", what, budget_ms, host.script_path);
        stop(true);
        return true;
    }
    if (!script_pool_soft_tripped()) return false;
    janet_interpreter_interrupt_handled(NULL);
    janet_gcroot(*keep);
    janet_collect();
    janet_gcunroot(*keep);
    size_t live = script_pool_live();
    if (live > host.config.soft_limit) {
        fail("%s holds %zu KiB, over the %zu KiB limit; stopped until %s changes", what, live >> 10,
             host.config.soft_limit >> 10, host.script_path);
        stop(true);
        return true;
    }
    script_pool_rearm_soft_limit();
    return false;
}

static void report_raise(const char *what, JanetSignal signal, Janet err, JanetFiber *fiber) {
    if (signal == JANET_SIGNAL_INTERRUPT) {
        fail("%s was interrupted at the memory limit", what);
        return;
    }
    if (fail("%s raised %s", what, (const char *)janet_formatc("%q", err))) janet_stacktrace(fiber, err);
}

// --- loading ----------------------------------------------------------------------------------

static bool file_mtime(const char *path, struct timespec *mtime) {
    struct stat info;
    if (stat(path, &info) != 0) return false;
    *mtime = info.st_mtim;
    return true;
}

static bool read_source(void) {
    free(host.source);
    host.source = NULL;
    FILE *file = fopen(host.script_path, "rb");
    if (!file) return false;
    long size = -1;
    if (fseek(file, 0, SEEK_END) == 0 && (size = ftell(file)) >= 0 && fseek(file, 0, SEEK_SET) == 0) {
        host.source = malloc((size_t)size + 1);
        if (host.source && fread(host.source, 1, (size_t)size, file) == (size_t)size) {
            host.source[size] = '\0';
        } else {
            free(host.source);
            host.source = NULL;
        }
    }
    fclose(file);
    return host.source != NULL;
}

// Compiles and runs one top-level form; false when loading must end. An interrupt is left for the
// caller to explain, once it knows whether the watchdog or the memory limit sent it.
static bool run_form(Janet form, bool *interrupted) {
    JanetCompileResult compiled = janet_compile(form, host.env, janet_cstring(host.script_path));
    if (compiled.status != JANET_COMPILE_OK) {
        fail("%s:%d: %s", host.script_path, compiled.error_mapping.line, (const char *)compiled.error);
        return false;
    }
    JanetFiber *fiber = janet_fiber(janet_thunk(compiled.funcdef), 64, 0, NULL);
    fiber->env = host.env;
    Janet out;
    JanetSignal signal = janet_continue(fiber, janet_wrap_nil(), &out);
    *interrupted = signal == JANET_SIGNAL_INTERRUPT;
    if (signal != JANET_SIGNAL_OK && !*interrupted) report_raise("loading", signal, out, fiber);
    return signal == JANET_SIGNAL_OK;
}

// Runs the script's top level into a fresh environment, under one watchdog budget.
static bool load_script(void) {
    if (!read_source()) {
        fail("cannot read %s", host.script_path);
        return false;
    }
    host.env = janet_env_for_script(host.whitelist);
    janet_gcroot(janet_wrap_table(host.env));
    JanetParser *parser = janet_abstract(&janet_parser_type, sizeof(JanetParser));
    janet_parser_init(parser);
    janet_gcroot(janet_wrap_abstract(parser));

    watchdog_arm(host.config.load_budget_ms);
    bool ok = true, interrupted = false;
    for (const char *c = host.source; ok; c++) {
        if (*c) {
            janet_parser_consume(parser, (uint8_t)*c);
        } else {
            janet_parser_eof(parser);
        }
        while (ok && janet_parser_has_more(parser)) ok = run_form(janet_parser_produce(parser), &interrupted);
        if (janet_parser_status(parser) == JANET_PARSE_ERROR) {
            fail("%s: %s", host.script_path, janet_parser_error(parser));
            ok = false;
        }
        if (!*c) break;
    }
    Janet nothing = janet_wrap_nil();
    if (stopped_by_limits("loading", host.config.load_budget_ms, &nothing)) return false;
    janet_gcunroot(janet_wrap_abstract(parser));
    if (interrupted) report_raise("loading", JANET_SIGNAL_INTERRUPT, nothing, NULL);
    if (!ok) return false;

    Janet ui;
    if (janet_resolve(host.env, janet_csymbol("ui"), &ui) == JANET_BINDING_NONE || !janet_checktype(ui, JANET_FUNCTION)) {
        fail("%s defines no function `ui`", host.script_path);
        return false;
    }
    host.ui = janet_unwrap_function(ui);
    return true;
}

void janet_host_reload_if_changed(void) {
    struct timespec mtime;
    if (!file_mtime(host.script_path, &mtime)) {
        if (!host.ui) fail("cannot read %s", host.script_path);
        return;
    }
    if (mtime.tv_sec == host.loaded_mtime.tv_sec && mtime.tv_nsec == host.loaded_mtime.tv_nsec) return;
    host.loaded_mtime = mtime;
    if (setjmp(host.unwind)) {
        stop_exhausted("loading");
        return;
    }
    script_pool_set_unwind(&host.unwind);
    vm_discard(true);
    vm_start();
    host.error[0] = '\0';
    host.parked = !load_script();
    script_pool_set_unwind(NULL);
}

// --- the frame --------------------------------------------------------------------------------

// The view model as a frozen struct, so a script cannot mutate what it is shown.
static Janet view_model_value(const ViewModel *vm) {
    JanetKV *fields = janet_struct_begin(2);
    janet_struct_put(fields, janet_ckeywordv("player"), janet_cstringv(vm->player_name));
    janet_struct_put(fields, janet_ckeywordv("items"), janet_wrap_integer(vm->item_count));
    return janet_wrap_struct(janet_struct_end(fields));
}

static bool call_ui(const ViewModel *vm, Janet *tree) {
    Janet argv[1] = {view_model_value(vm)};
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

    watchdog_arm(host.config.frame_budget_ms);
    Janet out;
    JanetSignal signal = janet_continue(host.fiber, janet_wrap_nil(), &out);
    if (stopped_by_limits("`ui`", host.config.frame_budget_ms, &out)) return false;
    if (signal != JANET_SIGNAL_OK) {
        report_raise("`ui`", signal, out, host.fiber);
        return false;
    }

    janet_gcroot(out);
    host.tree = out;
    host.has_tree = true;
    host.error[0] = '\0';
    *tree = out;
    return true;
}

bool janet_host_frame(const ViewModel *vm, Janet *tree) {
    if (host.parked || !host.ui) return false;
    if (setjmp(host.unwind)) {
        stop_exhausted("`ui`");
        return false;
    }
    script_pool_set_unwind(&host.unwind);
    bool ok = call_ui(vm, tree);
    script_pool_set_unwind(NULL);
    return ok;
}

bool janet_host_describe(Janet value, char *out, size_t size) {
    if (setjmp(host.unwind)) {
        stop_exhausted("formatting an intent");
        return false;
    }
    script_pool_set_unwind(&host.unwind);
    snprintf(out, size, "%s", (const char *)janet_formatc("%n", value));
    script_pool_set_unwind(NULL);
    return true;
}

void janet_host_end_frame(void) {
    if (host.has_tree) {
        janet_gcunroot(host.tree);
        host.has_tree = false;
    }
    janet_collect();
}

// --- setup ------------------------------------------------------------------------------------

void janet_host_init(const char *script_path, const JanetHostConfig *config) {
    host.config = *config;
    host.script_path = script_path;
    script_pool_init(config->block, config->block_size, PINNED_BYTES);
    script_pool_set_soft_limit(config->soft_limit, interrupt_on_soft_limit);
    script_pool_pinning(true);
    host.pristine = janet_vm_alloc();
    janet_vm_save(host.pristine);
    script_pool_pinning(false);
    vm_start();
    watchdog_start(interrupt_vm, janet_local_vm());
}

void janet_host_shutdown(void) {
    watchdog_stop();
    vm_discard(true);
    free(host.source);
    host.source = NULL;
}

const char *janet_host_error(void) {
    return host.error;
}

size_t janet_host_heap_live(void) {
    return script_pool_live();
}
