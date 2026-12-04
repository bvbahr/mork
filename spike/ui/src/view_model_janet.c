// strnlen.
#define _POSIX_C_SOURCE 200809L

#include "view_model_janet.h"

#include <string.h>

// --- the view model, out ----------------------------------------------------------------------

static Janet keyword(const char *name) {
    return janet_ckeywordv(name);
}

static Janet text_value(const char *text, size_t capacity) {
    return janet_stringv((const uint8_t *)text, (int32_t)strnlen(text, capacity));
}

static Janet keyword_value(const char *text, size_t capacity) {
    return janet_keywordv((const uint8_t *)text, (int32_t)strnlen(text, capacity));
}

// How the item stacks: its kind and the limits of a stack in a grid and in a pile.
static Janet stack_value(const MorkKind *kind) {
    JanetKV *fields = janet_struct_begin(3);
    janet_struct_put(fields, keyword("kind"), keyword_value(kind->key, sizeof kind->key));
    janet_struct_put(fields, keyword("limit"), janet_wrap_integer(kind->stack));
    janet_struct_put(fields, keyword("pile"), janet_wrap_integer(kind->pile));
    return janet_wrap_struct(janet_struct_end(fields));
}

static Janet item_value(const ViewModel *vm, const ItemView *item, bool in_grid) {
    if (item->id == 0) return janet_wrap_nil();
    const MorkKind *kind = &vm->kinds[item->kind];
    bool stacks = kind->stack > 0;
    bool short_name = kind->short_name[0] != '\0';
    JanetKV *fields = janet_struct_begin(9 + (stacks ? 1 : 0) + (item->opens >= 0 ? 1 : 0) + (in_grid ? 3 : 0)
                                        + (short_name ? 1 : 0));
    janet_struct_put(fields, keyword("id"), janet_wrap_number(item->id));
    janet_struct_put(fields, keyword("kind"), keyword_value(kind->key, sizeof kind->key));
    janet_struct_put(fields, keyword("name"), text_value(kind->name, sizeof kind->name));
    if (short_name) janet_struct_put(fields, keyword("short"), text_value(kind->short_name, sizeof kind->short_name));
    janet_struct_put(fields, keyword("category"), keyword(view_model_category_name(view_model_category_of(kind))));
    janet_struct_put(fields, keyword("count"), janet_wrap_integer(item->count));
    janet_struct_put(fields, keyword("weight"), janet_wrap_number(kind->weight));
    janet_struct_put(fields, keyword("condition"), janet_wrap_number(item->condition));
    janet_struct_put(fields, keyword("w"), janet_wrap_integer(kind->w));
    janet_struct_put(fields, keyword("h"), janet_wrap_integer(kind->h));
    if (stacks) janet_struct_put(fields, keyword("stack"), stack_value(kind));
    if (item->opens >= 0) janet_struct_put(fields, keyword("opens"), keyword(view_model_container_name(item->opens)));
    if (in_grid) {
        janet_struct_put(fields, keyword("x"), janet_wrap_integer(item->x));
        janet_struct_put(fields, keyword("y"), janet_wrap_integer(item->y));
        janet_struct_put(fields, keyword("rotated"), janet_wrap_boolean(item->rotated));
    }
    return janet_wrap_struct(janet_struct_end(fields));
}

static Janet items_value(const ViewModel *vm, const ContainerView *container, bool in_grid) {
    Janet *items = janet_tuple_begin(container->item_count);
    for (int i = 0; i < container->item_count; i++) items[i] = item_value(vm, &container->items[i], in_grid);
    return janet_wrap_tuple(janet_tuple_end(items));
}

static Janet container_value(const ViewModel *vm, const ContainerView *container) {
    JanetKV *fields;
    switch ((ContainerLayout)container->layout) {
    case LAYOUT_SLOTS:
        fields = janet_struct_begin(4);
        janet_struct_put(fields, keyword("layout"), keyword("slots"));
        janet_struct_put(fields, keyword("columns"), janet_wrap_integer(container->columns));
        janet_struct_put(fields, keyword("slots"), items_value(vm, container, false));
        break;
    case LAYOUT_GRID:
        fields = janet_struct_begin(5);
        janet_struct_put(fields, keyword("layout"), keyword("grid"));
        janet_struct_put(fields, keyword("width"), janet_wrap_integer(container->width));
        janet_struct_put(fields, keyword("height"), janet_wrap_integer(container->height));
        janet_struct_put(fields, keyword("items"), items_value(vm, container, true));
        break;
    case LAYOUT_PILE:
    default:
        fields = janet_struct_begin(4);
        janet_struct_put(fields, keyword("layout"), keyword("pile"));
        janet_struct_put(fields, keyword("capacity"), janet_wrap_integer(container->capacity));
        janet_struct_put(fields, keyword("rows"), items_value(vm, container, false));
        break;
    }
    janet_struct_put(fields, keyword("open"), janet_wrap_boolean(container->open));
    return janet_wrap_struct(janet_struct_end(fields));
}

// {:to :crate :seconds 1.4}, or {:to :equipped :seconds 2.1 :refusal :not-worn-there}
static Janet option_value(const MoveOption *option) {
    bool refused = option->refusal != REFUSAL_NONE;
    JanetKV *fields = janet_struct_begin(refused ? 3 : 2);
    janet_struct_put(fields, keyword("to"), keyword(view_model_container_name(option->container)));
    janet_struct_put(fields, keyword("seconds"), janet_wrap_number(option->seconds));
    if (refused) janet_struct_put(fields, keyword("refusal"), keyword(view_model_refusal_name(option->refusal)));
    return janet_wrap_struct(janet_struct_end(fields));
}

// {:item 12 :from :pockets :to :crate :seconds 2.0 :elapsed 0.5}, :elapsed as of the model's
// time, which only the move under way has.
static Janet move_value(const ViewModel *vm, const MoveJob *move) {
    bool started = move == &vm->moves[0];
    JanetKV *fields = janet_struct_begin(started ? 5 : 4);
    janet_struct_put(fields, keyword("item"), janet_wrap_number(move->intent.from.item));
    janet_struct_put(fields, keyword("from"), keyword(view_model_container_name(move->from)));
    janet_struct_put(fields, keyword("to"), keyword(view_model_container_name(move->to)));
    janet_struct_put(fields, keyword("seconds"), janet_wrap_number(move->seconds));
    if (started) janet_struct_put(fields, keyword("elapsed"), janet_wrap_number(vm->time - move->started));
    return janet_wrap_struct(janet_struct_end(fields));
}

Janet view_model_janet(const ViewModel *vm) {
    JanetKV *containers = janet_struct_begin(CONTAINER_COUNT);
    for (int c = 0; c < CONTAINER_COUNT; c++) {
        janet_struct_put(containers, keyword(view_model_container_name(c)), container_value(vm, &vm->containers[c]));
    }
    Janet *options = janet_tuple_begin(vm->option_count);
    for (int o = 0; o < vm->option_count; o++) options[o] = option_value(&vm->options[o]);
    Janet *moves = janet_tuple_begin(vm->move_count);
    for (int m = 0; m < vm->move_count; m++) moves[m] = move_value(vm, &vm->moves[m]);
    JanetKV *fields = janet_struct_begin(11);
    janet_struct_put(fields, keyword("find"), text_value(vm->find, sizeof vm->find));
    janet_struct_put(fields, keyword("options"), janet_wrap_tuple(janet_tuple_end(options)));
    janet_struct_put(fields, keyword("moves"), janet_wrap_tuple(janet_tuple_end(moves)));
    janet_struct_put(fields, keyword("player"), text_value(vm->player_name, sizeof vm->player_name));
    janet_struct_put(fields, keyword("items"), janet_wrap_integer(view_model_item_count(vm)));
    janet_struct_put(fields, keyword("health"), janet_wrap_integer(vm->health));
    janet_struct_put(fields, keyword("health-max"), janet_wrap_integer(vm->health_max));
    janet_struct_put(fields, keyword("held"), janet_wrap_integer(vm->held));
    janet_struct_put(fields, keyword("selected"), vm->selected ? janet_wrap_number(vm->selected) : janet_wrap_nil());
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
    {"quick-move", INTENT_QUICK_MOVE},
    {"cancel-moves", INTENT_CANCEL_MOVES},
    {"split-stack", INTENT_SPLIT_STACK},
    {"drop-item", INTENT_DROP_ITEM},
    {"use-item", INTENT_USE_ITEM},
    {"select-item", INTENT_SELECT_ITEM},
    {"toggle-container", INTENT_TOGGLE_CONTAINER},
    {"find", INTENT_FIND},
};

static int container_of(Janet value) {
    if (!janet_checktype(value, JANET_KEYWORD)) return -1;
    const uint8_t *name = janet_unwrap_keyword(value);
    return view_model_container_by_name((const char *)name, (size_t)janet_string_length(name));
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

// An integer from `min` to `max`, or false.
static bool integer_in(Janet value, int32_t min, int32_t max, int32_t *out) {
    if (!janet_checkint(value)) return false;
    *out = janet_unwrap_integer(value);
    return *out >= min && *out <= max;
}

// [:hotbar 3]
static bool read_slot_place(Janet value, Place *place) {
    const Janet *items;
    int32_t count, index;
    if (!janet_indexed_view(value, &items, &count) || count != 2) return false;
    int container = container_of(items[0]);
    if (container < 0 || !integer_in(items[1], 0, VIEW_MODEL_MAX_ITEMS - 1, &index)) return false;
    *place = (Place){.kind = PLACE_SLOT, .container = (int8_t)container, .index = (int8_t)index};
    return true;
}

// {:item 12}, {:grid :pockets :x 1 :y 0 :rotated true}, {:pile :floor} or {:into :crate}
static bool read_keyed_place(Janet value, Place *place) {
    Janet item = arg(value, "item"), grid = arg(value, "grid"), pile = arg(value, "pile"), into = arg(value, "into");
    if (!janet_checktype(item, JANET_NIL)) {
        double id = janet_checktype(item, JANET_NUMBER) ? janet_unwrap_number(item) : 0.0;
        if (!(id >= 1.0 && id <= (double)UINT32_MAX && id == (double)(uint32_t)id)) return false;
        *place = (Place){.kind = PLACE_ITEM, .item = (uint32_t)id};
        return true;
    }
    if (!janet_checktype(grid, JANET_NIL)) {
        int32_t x, y;
        int container = container_of(grid);
        if (container < 0 || !integer_in(arg(value, "x"), 0, VIEW_MODEL_MAX_CELLS - 1, &x)
            || !integer_in(arg(value, "y"), 0, VIEW_MODEL_MAX_CELLS - 1, &y)) {
            return false;
        }
        *place = (Place){.kind = PLACE_CELL, .container = (int8_t)container, .x = (int8_t)x, .y = (int8_t)y,
                         .rotated = janet_truthy(arg(value, "rotated"))};
        return true;
    }
    bool is_pile = !janet_checktype(pile, JANET_NIL);
    int container = container_of(is_pile ? pile : into);
    if (container < 0) return false;
    *place = (Place){.kind = is_pile ? PLACE_PILE : PLACE_INTO, .container = (int8_t)container};
    return true;
}

// :text, a string that fits.
static bool read_text(Janet args, char text[INTENT_MAX_TEXT]) {
    Janet value = arg(args, "text");
    if (!janet_checktype(value, JANET_STRING)) return false;
    const uint8_t *bytes = janet_unwrap_string(value);
    int32_t length = janet_string_length(bytes);
    if (length >= INTENT_MAX_TEXT || memchr(bytes, 0, (size_t)length)) return false;
    memcpy(text, bytes, (size_t)length);
    text[length] = '\0';
    return true;
}

static bool read_place(Janet value, Place *place) {
    return janet_checktypes(value, JANET_TFLAG_DICTIONARY) ? read_keyed_place(value, place) : read_slot_place(value, place);
}

// :count, when given, is at least one.
static bool read_count(Janet args, int *count) {
    Janet value = arg(args, "count");
    int32_t n = 0;
    if (!janet_checktype(value, JANET_NIL) && !integer_in(value, 1, UINT16_MAX, &n)) return false;
    *count = n;
    return true;
}

bool intent_read(Janet value, Intent *out) {
    const Janet *items;
    int32_t count;
    if (!janet_indexed_view(value, &items, &count) || count != 3 || !janet_keyeq(items[0], "intent")) return false;
    *out = (Intent){.verb = INTENT_NONE, .container = -1};
    for (size_t v = 0; v < sizeof verbs / sizeof verbs[0]; v++) {
        if (janet_keyeq(items[1], verbs[v].name)) out->verb = verbs[v].verb;
    }
    Janet args = items[2];
    switch (out->verb) {
    case INTENT_NONE: return false;
    case INTENT_MOVE_ITEM:
        return read_place(arg(args, "from"), &out->from) && read_place(arg(args, "to"), &out->to)
            && read_count(args, &out->count);
    case INTENT_SPLIT_STACK: return read_place(arg(args, "at"), &out->from) && read_count(args, &out->count);
    case INTENT_QUICK_MOVE:
    case INTENT_DROP_ITEM:
    case INTENT_USE_ITEM:
    case INTENT_SELECT_ITEM: return read_place(arg(args, "at"), &out->from);
    case INTENT_CANCEL_MOVES: return true;
    case INTENT_TOGGLE_CONTAINER: return (out->container = (int8_t)container_of(arg(args, "id"))) >= 0;
    case INTENT_FIND: return read_text(args, out->text);
    }
    return false;
}
