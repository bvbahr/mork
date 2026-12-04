#include "janet_host.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static struct {
    JanetFunction *ui;   // the script's `ui`, rooted through `env`; NULL when the load failed
    JanetFiber *fiber;   // reused for every call to `ui`, rooted
    Janet tree;          // the last tree returned, rooted until the next frame
    bool has_tree;
    char error[1024];
} host;

// The environment the script runs in, a child of the base environment so the script's own
// definitions never leak into the base. The one place to swap in a whitelist and sandbox.
static JanetTable *script_env(void) {
    JanetTable *env = janet_table(0);
    env->proto = janet_core_env(NULL);
    return env;
}

// Records a failure, printing it once rather than every frame it repeats.
static void fail(const char *message, JanetFiber *fiber, Janet err) {
    if (strcmp(host.error, message) == 0) return;
    snprintf(host.error, sizeof host.error, "%s", message);
    fprintf(stderr, "ui script: %s\n", message);
    if (fiber) janet_stacktrace(fiber, err);
}

static char *read_file(const char *path, long *size) {
    FILE *file = fopen(path, "rb");
    if (!file) return NULL;
    char *bytes = NULL;
    if (fseek(file, 0, SEEK_END) == 0 && (*size = ftell(file)) >= 0 && fseek(file, 0, SEEK_SET) == 0) {
        bytes = malloc((size_t)*size + 1);
        if (bytes && fread(bytes, 1, (size_t)*size, file) != (size_t)*size) {
            free(bytes);
            bytes = NULL;
        }
    }
    fclose(file);
    return bytes;
}

static void load(const char *script_path) {
    long size = 0;
    char *source = read_file(script_path, &size);
    if (!source) {
        char message[512];
        snprintf(message, sizeof message, "cannot read %s", script_path);
        fail(message, NULL, janet_wrap_nil());
        return;
    }
    JanetTable *env = script_env();
    janet_gcroot(janet_wrap_table(env));
    Janet result;
    // janet_dobytes prints its own compile and runtime errors.
    int status = janet_dobytes(env, (const uint8_t *)source, (int32_t)size, script_path, &result);
    free(source);
    if (status != 0) {
        fail("the script failed to load", NULL, janet_wrap_nil());
        return;
    }
    Janet ui;
    if (janet_resolve(env, janet_csymbol("ui"), &ui) == JANET_BINDING_NONE || !janet_checktype(ui, JANET_FUNCTION)) {
        fail("the script defines no function `ui`", NULL, janet_wrap_nil());
        return;
    }
    host.ui = janet_unwrap_function(ui);
}

void janet_host_init(const char *script_path) {
    janet_init();
    load(script_path);
}

void janet_host_shutdown(void) {
    janet_deinit();
    memset(&host, 0, sizeof host);
}

// The view model as a frozen struct, so a script cannot mutate what it is shown.
static Janet view_model_value(const ViewModel *vm) {
    JanetKV *fields = janet_struct_begin(2);
    janet_struct_put(fields, janet_ckeywordv("player"), janet_cstringv(vm->player_name));
    janet_struct_put(fields, janet_ckeywordv("items"), janet_wrap_integer(vm->item_count));
    return janet_wrap_struct(janet_struct_end(fields));
}

bool janet_host_frame(const ViewModel *vm, Janet *tree) {
    if (host.has_tree) {
        janet_gcunroot(host.tree);
        host.has_tree = false;
    }
    if (!host.ui) return false;

    JanetFiber *previous = host.fiber;
    Janet argv[1] = {view_model_value(vm)};
    Janet out;
    JanetSignal signal = janet_pcall(host.ui, 1, argv, &out, &host.fiber);
    if (host.fiber != previous) janet_gcroot(janet_wrap_fiber(host.fiber));
    if (signal != JANET_SIGNAL_OK) {
        fail((const char *)janet_formatc("`ui` raised %n", out), host.fiber, out);
        return false;
    }

    // The caller formats intents through Janet while walking the tree, which may collect.
    janet_gcroot(out);
    host.tree = out;
    host.has_tree = true;
    host.error[0] = '\0';
    *tree = out;
    return true;
}

const char *janet_host_error(void) {
    return host.error;
}
