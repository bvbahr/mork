// strnlen.
#define _POSIX_C_SOURCE 200809L

#include "view_model_janet.h"

#include <string.h>

// --- the view model, out ----------------------------------------------------------------------

static Janet keyword(const char *name) {
    return janet_ckeywordv(name);
}

static Janet place_value(ItemPlace place) {
    if (place.container < 0) return janet_wrap_nil();
    Janet items[2] = {keyword(view_model_container_name(place.container)), janet_wrap_integer(place.index)};
    return janet_wrap_tuple(janet_tuple_n(items, 2));
}

static Janet item_value(const ItemView *item) {
    if (item->id == 0) return janet_wrap_nil();
    JanetKV *fields = janet_struct_begin(item->opens >= 0 ? 8 : 7);
    size_t name_length = strnlen(item->name, sizeof item->name);
    janet_struct_put(fields, keyword("id"), janet_wrap_number(item->id));
    janet_struct_put(fields, keyword("name"), janet_stringv((const uint8_t *)item->name, (int32_t)name_length));
    janet_struct_put(fields, keyword("count"), janet_wrap_integer(item->count));
    janet_struct_put(fields, keyword("max-stack"), janet_wrap_integer(item->max_stack));
    janet_struct_put(fields, keyword("weight"), janet_wrap_number(item->weight));
    janet_struct_put(fields, keyword("condition"), janet_wrap_number(item->condition));
    janet_struct_put(fields, keyword("category"), keyword(view_model_category_name(item->category)));
    if (item->opens >= 0) janet_struct_put(fields, keyword("opens"), keyword(view_model_container_name(item->opens)));
    return janet_wrap_struct(janet_struct_end(fields));
}

static Janet container_value(const ContainerView *container) {
    Janet *slots = janet_tuple_begin(container->slot_count);
    for (int s = 0; s < container->slot_count; s++) slots[s] = item_value(&container->slots[s]);
    JanetKV *fields = janet_struct_begin(3);
    janet_struct_put(fields, keyword("columns"), janet_wrap_integer(container->columns));
    janet_struct_put(fields, keyword("open"), janet_wrap_boolean(container->open));
    janet_struct_put(fields, keyword("slots"), janet_wrap_tuple(janet_tuple_end(slots)));
    return janet_wrap_struct(janet_struct_end(fields));
}

Janet view_model_janet(const ViewModel *vm) {
    JanetKV *containers = janet_struct_begin(CONTAINER_COUNT);
    for (int c = 0; c < CONTAINER_COUNT; c++) {
        janet_struct_put(containers, keyword(view_model_container_name(c)), container_value(&vm->containers[c]));
    }
    JanetKV *fields = janet_struct_begin(8);
    size_t name_length = strnlen(vm->player_name, sizeof vm->player_name);
    janet_struct_put(fields, keyword("player"), janet_stringv((const uint8_t *)vm->player_name, (int32_t)name_length));
    janet_struct_put(fields, keyword("items"), janet_wrap_integer(view_model_item_count(vm)));
    janet_struct_put(fields, keyword("health"), janet_wrap_integer(vm->health));
    janet_struct_put(fields, keyword("health-max"), janet_wrap_integer(vm->health_max));
    janet_struct_put(fields, keyword("held"), janet_wrap_integer(vm->held));
    janet_struct_put(fields, keyword("selected"), place_value(vm->selected));
    janet_struct_put(fields, keyword("containers"), janet_wrap_struct(janet_struct_end(containers)));
    janet_struct_put(fields, keyword("revision"), janet_wrap_number((double)vm->revision));
    return janet_wrap_struct(janet_struct_end(fields));
}

// --- intents, in ------------------------------------------------------------------------------

static const struct {
    const char *name;
    IntentVerb verb;
} verbs[] = {
    {"move-item", INTENT_MOVE_ITEM},
    {"split-stack", INTENT_SPLIT_STACK},
    {"drop-item", INTENT_DROP_ITEM},
    {"use-item", INTENT_USE_ITEM},
    {"select-slot", INTENT_SELECT_SLOT},
    {"toggle-container", INTENT_TOGGLE_CONTAINER},
};

static int container_of(Janet value) {
    if (!janet_checktype(value, JANET_KEYWORD)) return -1;
    const uint8_t *name = janet_unwrap_keyword(value);
    return view_model_container_by_name((const char *)name, (size_t)janet_string_length(name));
}

static bool read_place(Janet value, ItemPlace *place) {
    const Janet *items;
    int32_t count;
    if (!janet_indexed_view(value, &items, &count) || count != 2) return false;
    int container = container_of(items[0]);
    if (container < 0 || !janet_checkint(items[1])) return false;
    int32_t index = janet_unwrap_integer(items[1]);
    if (index < 0 || index >= VIEW_MODEL_MAX_SLOTS) return false;
    *place = (ItemPlace){(int8_t)container, (int8_t)index};
    return true;
}

// Looks the key up by name, as making the keyword to look it up by could allocate.
static Janet arg(Janet args, const char *key) {
    const JanetKV *kvs;
    int32_t length, capacity;
    if (!janet_dictionary_view(args, &kvs, &length, &capacity)) return janet_wrap_nil();
    for (int32_t i = 0; i < capacity; i++) {
        if (janet_keyeq(kvs[i].key, key)) return kvs[i].value;
    }
    return janet_wrap_nil();
}

bool intent_read(Janet value, Intent *out) {
    const Janet *items;
    int32_t count;
    if (!janet_indexed_view(value, &items, &count) || count != 3 || !janet_keyeq(items[0], "intent")) return false;
    *out = (Intent){.verb = INTENT_NONE, .from = {-1, -1}, .to = {-1, -1}, .container = -1};
    for (size_t v = 0; v < sizeof verbs / sizeof verbs[0]; v++) {
        if (janet_keyeq(items[1], verbs[v].name)) out->verb = verbs[v].verb;
    }
    Janet args = items[2];
    switch (out->verb) {
    case INTENT_NONE: return false;
    case INTENT_MOVE_ITEM: return read_place(arg(args, "from"), &out->from) && read_place(arg(args, "to"), &out->to);
    case INTENT_SPLIT_STACK:
    case INTENT_DROP_ITEM:
    case INTENT_USE_ITEM:
    case INTENT_SELECT_SLOT: return read_place(arg(args, "at"), &out->from);
    case INTENT_TOGGLE_CONTAINER: return (out->container = (int8_t)container_of(arg(args, "id"))) >= 0;
    }
    return false;
}
