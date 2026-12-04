#include "janet_env.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

// Pure functions over script-owned data. Left off on purpose: everything reaching files, the OS,
// fibers, the environment, compilation or bytecode; peg/* and string bulk builders, which run
// long in C where the watchdog cannot interrupt; blshift/brshift, whose out-of-range shifts are
// undefined behaviour in the VM.
static const char *const functions[] = {
    "+", "-", "*", "/", "%", "<", ">", "<=", ">=", "=", "not=", "not", "inc", "dec", "min", "max",
    "length", "get", "in", "get-in", "put", "keys", "values", "pairs", "next",
    "tuple", "array", "struct", "table", "string", "keyword", "describe", "type",
    "nil?", "number?", "string?", "keyword?", "tuple?", "array?", "struct?", "table?",
    "indexed?", "dictionary?", "empty?", "even?", "odd?", "zero?", "pos?", "neg?",
    "first", "last", "slice", "reverse", "map", "filter", "reduce", "range", "take", "drop",
    "find", "sort", "sorted", "array/push", "string/join", "string/format", "error",
    "string/find", "string/ascii-lower",
};

// Macros, each with a sample program that uses it in every form a script may: the audit compiles
// the sample in a script's environment and expands each call of the macro in it. Scripts may also
// define macros of their own (`defmacro` is off the list, but `def` honours `:macro` metadata).
// That opens no door: a script macro runs in the script's sandboxed environment and can put
// into its expansion only values the script already holds.
static const struct {
    const char *name;
    const char *sample;  // NULL for a macro only other macros' expansions call
} macros[] = {
    {"defn", "(do (defn f [x] (+ x 1)) (defn g \"doc\" [& xs] xs))"},
    {"let", "(let [a 1 b 2] (+ a b))"},
    {"when", "(when true 1)"},
    {"unless", "(unless false 1)"},
    {"cond", "(cond false 1 true 2)"},
    {"case", "(case 1 1 :a 2 :b :c)"},
    {"and", "(and 1 2)"},
    {"or", "(or 1 2)"},
    {"each", "(each x [1 2] x)"},
    {"for", "(for i 0 3 i)"},
    {"loop", "(do (loop [x :in [1 2] :when x :unless false :let [y x] :repeat 2 :while true :until false"
             " :before 1 :after 1] y)"
             " (loop [i :range [0 3]] i) (loop [i :range-to [0 3]] i) (loop [i :down [3 0]] i)"
             " (loop [i :down-to [3 0]] i) (loop [k :keys {:a 1}] k) (loop [[k v] :pairs {:a 1}] v)"
             " (loop [x :iterate nil] x))"},
    {"seq", "(seq [i :range [0 6] :when (even? i)] i)"},
    {"->", "(-> 1 (+ 2))"},
    {"->>", "(->> 1 (+ 2))"},
    {"++", "(do (var x 1) (++ x))"},
    {"--", "(do (var x 1) (-- x))"},
    {"+=", "(do (var x 1) (+= x 2))"},
    // Called with a function value, which a script cannot write; seq and loop expand to it.
    {"as-macro", NULL},
};

enum { FUNCTION_COUNT = sizeof functions / sizeof functions[0], MACRO_COUNT = sizeof macros / sizeof macros[0] };

static JanetTable *copy_entry(JanetTable *whitelist, JanetTable *core, const char *name) {
    Janet symbol = janet_csymbolv(name);
    Janet entry = janet_table_get(core, symbol);
    if (!janet_checktype(entry, JANET_TABLE)) {
        fprintf(stderr, "whitelist: the core environment has no %s\n", name);
        abort();
    }
    janet_table_put(whitelist, symbol, entry);
    return janet_unwrap_table(entry);
}

static Janet parse_sample(const char *sample) {
    JanetParser parser;
    janet_parser_init(&parser);
    for (const char *c = sample; *c; c++) janet_parser_consume(&parser, (uint8_t)*c);
    janet_parser_eof(&parser);
    Janet form = janet_parser_has_more(&parser) ? janet_parser_produce(&parser) : janet_wrap_nil();
    janet_parser_deinit(&parser);
    return form;
}

// Finds a function value in `x` that `allowed` does not hold; nil when there is none.
static Janet find_foreign_function(Janet x, JanetTable *allowed) {
    if (janet_checktypes(x, JANET_TFLAG_FUNCTION | JANET_TFLAG_CFUNCTION)) {
        return janet_checktype(janet_table_get(allowed, x), JANET_NIL) ? x : janet_wrap_nil();
    }
    const Janet *items;
    const JanetKV *kvs;
    int32_t count, capacity;
    if (janet_indexed_view(x, &items, &count)) {
        for (int32_t i = 0; i < count; i++) {
            Janet found = find_foreign_function(items[i], allowed);
            if (!janet_checktype(found, JANET_NIL)) return found;
        }
    } else if (janet_dictionary_view(x, &kvs, &count, &capacity)) {
        for (int32_t i = 0; i < capacity; i++) {
            if (janet_checktype(kvs[i].key, JANET_NIL)) continue;
            Janet found = find_foreign_function(kvs[i].key, allowed);
            if (janet_checktype(found, JANET_NIL)) found = find_foreign_function(kvs[i].value, allowed);
            if (!janet_checktype(found, JANET_NIL)) return found;
        }
    }
    return janet_wrap_nil();
}

typedef struct MacroAudit {
    const char *name;
    Janet symbol;
    JanetFunction *macro;
    JanetTable *allowed;
} MacroAudit;

// Expands every call of the audited macro within `form`, aborting on a foreign function value.
static void audit_calls(const MacroAudit *audit, Janet form) {
    const Janet *items;
    int32_t length;
    if (!janet_checktype(form, JANET_TUPLE) || !janet_indexed_view(form, &items, &length)) return;
    for (int32_t i = 0; i < length; i++) audit_calls(audit, items[i]);
    if (length == 0 || !janet_equals(items[0], audit->symbol)) return;
    Janet expansion;
    if (janet_pcall(audit->macro, length - 1, items + 1, &expansion, NULL) != JANET_SIGNAL_OK) {
        fprintf(stderr, "whitelist: %s fails on its sample: %s\n", audit->name,
                (const char *)janet_formatc("%v", expansion));
        abort();
    }
    Janet foreign = find_foreign_function(expansion, audit->allowed);
    if (!janet_checktype(foreign, JANET_NIL)) {
        fprintf(stderr, "whitelist: %s expands to %s, which is not whitelisted\n", audit->name,
                (const char *)janet_formatc("%v", foreign));
        abort();
    }
}

static void audit_macro(const char *name, JanetTable *entry, const char *sample, JanetTable *whitelist,
                        JanetTable *allowed) {
    Janet macro = janet_table_get(entry, janet_ckeywordv("value"));
    if (!janet_checktype(macro, JANET_FUNCTION)) {
        fprintf(stderr, "whitelist: %s is not a macro\n", name);
        abort();
    }
    if (!sample) return;
    // Compiling runs macros, which may collect.
    Janet form = parse_sample(sample);
    Janet env = janet_wrap_table(janet_env_for_script(whitelist));
    janet_gcroot(form);
    janet_gcroot(env);
    // The sample must compile where scripts do: an expansion naming a symbol off the whitelist fails here.
    JanetCompileResult compiled = janet_compile(form, janet_unwrap_table(env), janet_cstring("whitelist"));
    if (compiled.status != JANET_COMPILE_OK) {
        fprintf(stderr, "whitelist: %s's sample does not compile: %s\n", name, (const char *)compiled.error);
        abort();
    }
    MacroAudit audit = {name, janet_csymbolv(name), janet_unwrap_function(macro), allowed};
    audit_calls(&audit, form);
    janet_gcunroot(env);
    janet_gcunroot(form);
}

// janet.c defines the core library's boot image for janet_core_env, but janet.h does not declare it.
extern const unsigned char *janet_core_image;
extern size_t janet_core_image_size;

// The core environment, read afresh from the boot image. janet_core_env would root it for the
// VM's life, and then every collection marks and sweeps the whole core library, which is most
// of a script's heap, though a script reaches only the whitelisted part of it.
static JanetTable *core_environment(void) {
    return janet_unwrap_table(janet_unmarshal(janet_core_image, janet_core_image_size, 0, janet_core_lookup_table(NULL), NULL));
}

JanetTable *janet_env_whitelist(void) {
    JanetTable *core = core_environment();
    JanetTable *whitelist = janet_table(FUNCTION_COUNT + MACRO_COUNT);
    // Every value a script may hold, keyed by itself, for the audit.
    JanetTable *allowed = janet_table(FUNCTION_COUNT);
    // The audit runs macros, which may collect; the core is let go once the whitelist is made.
    janet_gcroot(janet_wrap_table(core));
    janet_gcroot(janet_wrap_table(whitelist));
    janet_gcroot(janet_wrap_table(allowed));
    for (int i = 0; i < FUNCTION_COUNT; i++) {
        JanetTable *entry = copy_entry(whitelist, core, functions[i]);
        Janet value = janet_table_get(entry, janet_ckeywordv("value"));
        janet_table_put(allowed, value, janet_wrap_true());
    }
    JanetTable *entries[MACRO_COUNT];
    for (int i = 0; i < MACRO_COUNT; i++) entries[i] = copy_entry(whitelist, core, macros[i].name);
    // Audited after all are copied: a macro's expansion may hold another whitelisted macro.
    for (int i = 0; i < MACRO_COUNT; i++) {
        janet_table_put(allowed, janet_table_get(entries[i], janet_ckeywordv("value")), janet_wrap_true());
    }
    for (int i = 0; i < MACRO_COUNT; i++) {
        audit_macro(macros[i].name, entries[i], macros[i].sample, whitelist, allowed);
    }
    janet_gcunroot(janet_wrap_table(allowed));
    janet_gcunroot(janet_wrap_table(core));
    return whitelist;
}

JanetTable *janet_env_for_script(JanetTable *whitelist) {
    JanetTable *env = janet_table(0);
    env->proto = whitelist;
    return env;
}
