#include "inventory_model.h"

#include <stdio.h>
#include <string.h>

// --- the sample inventory ---------------------------------------------------------------------

static const struct {
    ContainerLayout layout;
    int columns, slots;   // slots
    int width, height;    // grid; a bag's comes from its kind
    bool open;
} layouts[CONTAINER_COUNT] = {
    [CONTAINER_HOTBAR] = {LAYOUT_SLOTS, 8, 8, 0, 0, true},
    [CONTAINER_EQUIPPED] = {LAYOUT_SLOTS, 1, 5, 0, 0, true},
    [CONTAINER_POCKETS] = {LAYOUT_GRID, 0, 0, 6, 3, true},
    [CONTAINER_BACKPACK] = {LAYOUT_GRID, 0, 0, 0, 0, true},
    [CONTAINER_FLOOR] = {LAYOUT_PILE, 0, 0, 0, 0, true},
    [CONTAINER_CRATE] = {LAYOUT_GRID, 0, 0, 6, 4, true},
};

// The worn slots, by the `worn` a kind names.
static const char *const worn_slots[] = {"head", "torso", "legs", "feet", "back"};

typedef struct SampleItem {
    ContainerId container;
    int x, y;             // slots: the slot is x
    bool rotated;
    const char *kind;
    int count;
    float condition;
    int opens;
} SampleItem;

// Sample data, standing in for what a server would send.
static const SampleItem samples[] = {
    {CONTAINER_HOTBAR, 0, 0, false, "hatchet", 1, 0.82f, -1},
    {CONTAINER_HOTBAR, 1, 0, false, "knife", 1, 0.64f, -1},
    {CONTAINER_HOTBAR, 2, 0, false, "water", 1, 1.0f, -1},
    {CONTAINER_HOTBAR, 3, 0, false, "bandage", 5, 1.0f, -1},
    {CONTAINER_HOTBAR, 4, 0, false, "torch", 2, 1.0f, -1},
    {CONTAINER_HOTBAR, 7, 0, false, "flare", 2, 1.0f, -1},
    {CONTAINER_EQUIPPED, 0, 0, false, "cap", 1, 0.71f, -1},
    {CONTAINER_EQUIPPED, 1, 0, false, "jacket", 1, 0.55f, -1},
    {CONTAINER_EQUIPPED, 2, 0, false, "trousers", 1, 0.8f, -1},
    {CONTAINER_EQUIPPED, 3, 0, false, "boots", 1, 0.38f, -1},
    {CONTAINER_EQUIPPED, 4, 0, false, "backpack", 1, 0.9f, CONTAINER_BACKPACK},
    {CONTAINER_POCKETS, 0, 0, false, "pistol", 1, 0.73f, -1},
    {CONTAINER_POCKETS, 2, 0, false, "shells", 18, 1.0f, -1},
    {CONTAINER_POCKETS, 3, 0, false, "shells", 24, 1.0f, -1},
    {CONTAINER_POCKETS, 2, 1, false, "rounds", 30, 1.0f, -1},
    {CONTAINER_POCKETS, 4, 0, false, "bandage", 4, 1.0f, -1},
    {CONTAINER_POCKETS, 0, 2, true, "torch", 1, 1.0f, -1},
    {CONTAINER_BACKPACK, 0, 0, false, "rifle", 1, 0.82f, -1},
    {CONTAINER_BACKPACK, 1, 0, false, "planks", 8, 1.0f, -1},
    {CONTAINER_BACKPACK, 2, 0, false, "rope", 2, 1.0f, -1},
    {CONTAINER_BACKPACK, 4, 0, false, "medkit", 1, 0.6f, -1},
    {CONTAINER_BACKPACK, 6, 0, false, "tuna", 4, 1.0f, -1},
    {CONTAINER_BACKPACK, 7, 0, false, "beans", 6, 1.0f, -1},
    {CONTAINER_BACKPACK, 6, 1, false, "shells", 10, 1.0f, -1},
    {CONTAINER_BACKPACK, 7, 1, false, "water", 1, 0.5f, -1},
    {CONTAINER_FLOOR, 0, 0, false, "planks", 120, 1.0f, -1},
    {CONTAINER_CRATE, 0, 0, false, "nails", 48, 1.0f, -1},
    {CONTAINER_CRATE, 1, 0, false, "beans", 3, 1.0f, -1},
    {CONTAINER_CRATE, 2, 0, false, "medkit", 1, 0.95f, -1},
    {CONTAINER_CRATE, 0, 2, true, "hatchet", 1, 0.4f, -1},
};

enum { SAMPLE_COUNT = sizeof samples / sizeof samples[0], MAX_CONTENT_BYTES = 1 << 16 };

static int kind_by_key(const ViewModel *vm, const char *key) {
    for (int k = 0; k < vm->kind_count; k++) {
        if (strncmp(vm->kinds[k].key, key, sizeof vm->kinds[k].key) == 0) return k;
    }
    return -1;
}

static bool read_kinds(ViewModel *vm, const char *path) {
    static char json[MAX_CONTENT_BYTES];
    FILE *file = fopen(path, "rb");
    if (!file) {
        fprintf(stderr, "cannot read the item kinds from %s\n", path);
        return false;
    }
    size_t length = fread(json, 1, sizeof json, file);
    bool whole = feof(file) && !ferror(file);
    fclose(file);
    if (!whole) {
        fprintf(stderr, "%s: cannot be read whole, or is over %d bytes\n", path, MAX_CONTENT_BYTES);
        return false;
    }
    char error[160];
    vm->kind_count = mork_content_parse((const uint8_t *)json, length, vm->kinds, VIEW_MODEL_MAX_KINDS, error, sizeof error);
    if (vm->kind_count < 0) {
        fprintf(stderr, "%s: %s\n", path, error);
        return false;
    }
    for (int k = 0; k < vm->kind_count; k++) {
        if (view_model_category_of(&vm->kinds[k]) == CATEGORY_COUNT) {
            fprintf(stderr, "%s: kinds[%d].category: is none the client knows\n", path, k);
            return false;
        }
    }
    return true;
}

static int grid_cells(const ContainerView *grid) {
    return grid->width * grid->height;
}

static bool grid_put(ViewModel *vm, ContainerView *grid, ItemView item, int x, int y, bool rotated) {
    const MorkKind *kind = &vm->kinds[item.kind];
    if (grid->item_count >= VIEW_MODEL_MAX_ITEMS
        || mork_inv_place(grid->cells, grid_cells(grid), grid->width, item.id, x, y, kind->w, kind->h, rotated) != 0) {
        return false;
    }
    item.x = (int8_t)x;
    item.y = (int8_t)y;
    item.rotated = rotated;
    grid->items[grid->item_count++] = item;
    return true;
}

// A bag's grid is as big as its kind's inside.
static bool size_bag(ViewModel *vm, int container, const MorkKind *kind) {
    ContainerView *bag = &vm->containers[container];
    if (kind->interior_w * kind->interior_h == 0 || kind->interior_w * kind->interior_h > VIEW_MODEL_MAX_CELLS) {
        fprintf(stderr, "a %s cannot hold a grid of %d by %d\n", kind->key, kind->interior_w, kind->interior_h);
        return false;
    }
    bag->width = (uint8_t)kind->interior_w;
    bag->height = (uint8_t)kind->interior_h;
    return true;
}

bool inventory_model_seed(ViewModel *vm, const char *content_path) {
    *vm = (ViewModel){.revision = 1, .player_name = "Ana", .health = 72, .health_max = 100};
    if (!read_kinds(vm, content_path)) return false;
    for (int c = 0; c < CONTAINER_COUNT; c++) {
        ContainerView *container = &vm->containers[c];
        container->layout = (uint8_t)layouts[c].layout;
        container->columns = (uint8_t)layouts[c].columns;
        container->width = (uint8_t)layouts[c].width;
        container->height = (uint8_t)layouts[c].height;
        container->open = layouts[c].open;
        container->item_count = (uint8_t)(layouts[c].layout == LAYOUT_SLOTS ? layouts[c].slots
                                          : layouts[c].layout == LAYOUT_PILE  ? 1
                                                                              : 0);
    }
    for (int i = 0; i < SAMPLE_COUNT; i++) {
        const SampleItem *s = &samples[i];
        int kind = kind_by_key(vm, s->kind);
        if (kind < 0) {
            fprintf(stderr, "%s: no kind '%s', which the sample inventory has\n", content_path, s->kind);
            return false;
        }
        if (s->opens >= 0 && !size_bag(vm, s->opens, &vm->kinds[kind])) return false;
        ItemView item = {.id = (uint32_t)i + 1, .kind = (uint16_t)kind, .count = (uint16_t)s->count,
                         .condition = s->condition, .opens = (int8_t)s->opens};
        ContainerView *container = &vm->containers[s->container];
        if (container->layout == LAYOUT_GRID) {
            if (!grid_put(vm, container, item, s->x, s->y, s->rotated)) {
                fprintf(stderr, "the sample %s does not fit at %d, %d\n", s->kind, s->x, s->y);
                return false;
            }
        } else {
            container->items[s->x] = item;
        }
    }
    return true;
}

// --- where items are --------------------------------------------------------------------------

// An item's place in the books: its container, and its slot or entry there.
typedef struct Where {
    int container;
    int index;
} Where;

static ItemView *item_at(ViewModel *vm, Where where) {
    return &vm->containers[where.container].items[where.index];
}

static bool find_in(const ViewModel *vm, int c, uint32_t id, Where *where) {
    const ContainerView *container = &vm->containers[c];
    if (id == 0) return false;
    for (int i = 0; i < container->item_count; i++) {
        if (container->items[i].id == id) {
            *where = (Where){c, i};
            return true;
        }
    }
    return false;
}

static bool find(const ViewModel *vm, uint32_t id, Where *where) {
    for (int c = 0; c < CONTAINER_COUNT; c++) {
        if (find_in(vm, c, id, where)) return true;
    }
    return false;
}

static uint32_t fresh_id(const ViewModel *vm) {
    uint32_t last = 0;
    for (int c = 0; c < CONTAINER_COUNT; c++) {
        const ContainerView *container = &vm->containers[c];
        for (int i = 0; i < container->item_count; i++) {
            if (container->items[i].id > last) last = container->items[i].id;
        }
    }
    return last + 1;
}

static bool within_reach(int c) {
    return c != CONTAINER_BACKPACK;
}

// Where the item that is container `c` lies; false when nothing holds it.
static bool holder_of(const ViewModel *vm, int c, Where *where) {
    for (int h = 0; h < CONTAINER_COUNT; h++) {
        const ContainerView *holder = &vm->containers[h];
        for (int i = 0; i < holder->item_count; i++) {
            if (holder->items[i].id != 0 && holder->items[i].opens == c) {
                *where = (Where){h, i};
                return true;
            }
        }
    }
    return false;
}

// Whether container `c` lies within container `outer`, at any depth.
static bool inside(const ViewModel *vm, int c, int outer) {
    for (int depth = 0; depth < CONTAINER_COUNT; depth++) {
        if (c == outer) return true;
        Where holder;
        if (!holder_of(vm, c, &holder)) return false;
        c = holder.container;
    }
    return false;
}

// Whether the player can reach container `c`: one within reach, or one held by one they can reach.
static bool reachable(const ViewModel *vm, int c) {
    for (int depth = 0; depth < CONTAINER_COUNT; depth++) {
        if (within_reach(c)) return true;
        Where holder;
        if (!holder_of(vm, c, &holder)) return false;
        c = holder.container;
    }
    return false;
}

static bool in_grid(const ContainerView *grid, int x, int y) {
    return x >= 0 && y >= 0 && x < grid->width && y < grid->height;
}

// The item a place names, which must be there and within reach.
static bool source_of(const ViewModel *vm, Place place, Where *where) {
    const ContainerView *container = place.kind == PLACE_ITEM ? NULL : &vm->containers[place.container];
    switch ((PlaceKind)place.kind) {
    case PLACE_NONE: return false;
    case PLACE_ITEM:
        if (!find(vm, place.item, where)) return false;
        break;
    case PLACE_SLOT:
        if (container->layout != LAYOUT_SLOTS || place.index >= container->item_count) return false;
        *where = (Where){place.container, place.index};
        break;
    case PLACE_CELL:
        if (container->layout != LAYOUT_GRID || !in_grid(container, place.x, place.y)) return false;
        if (!find_in(vm, place.container, container->cells[place.y * container->width + place.x], where)) return false;
        break;
    case PLACE_PILE:
        if (container->layout != LAYOUT_PILE) return false;
        *where = (Where){place.container, 0};
        break;
    }
    return vm->containers[where->container].items[where->index].id != 0 && reachable(vm, where->container);
}

// The place an item is to go, as a slot, a cell or a pile: an item names the place it lies at.
static bool target_of(const ViewModel *vm, Place place, Place *to) {
    *to = place;
    if (place.kind == PLACE_ITEM) {
        Where where;
        if (!find(vm, place.item, &where)) return false;
        const ItemView *item = &vm->containers[where.container].items[where.index];
        *to = (Place){.container = (int8_t)where.container};
        switch ((ContainerLayout)vm->containers[where.container].layout) {
        case LAYOUT_SLOTS: to->kind = PLACE_SLOT, to->index = (int8_t)where.index; break;
        case LAYOUT_GRID: to->kind = PLACE_CELL, to->x = item->x, to->y = item->y; break;
        case LAYOUT_PILE: to->kind = PLACE_PILE; break;
        }
    }
    const ContainerView *container = &vm->containers[to->container];
    bool shaped = (to->kind == PLACE_SLOT && container->layout == LAYOUT_SLOTS && to->index < container->item_count)
               || (to->kind == PLACE_CELL && container->layout == LAYOUT_GRID)
               || (to->kind == PLACE_PILE && container->layout == LAYOUT_PILE);
    return shaped && reachable(vm, to->container);
}

// Whether `item` may lie in container `c`, at `slot` if it has slots: a worn slot takes what is
// worn there, and no bag goes inside itself.
static bool accepts(const ViewModel *vm, int c, int slot, const ItemView *item) {
    if (item->id == 0) return true;
    if (c == CONTAINER_EQUIPPED && strncmp(vm->kinds[item->kind].worn, worn_slots[slot], sizeof vm->kinds[0].worn) != 0) {
        return false;
    }
    return item->opens < 0 || !inside(vm, c, item->opens);
}

// --- changing the books -----------------------------------------------------------------------

// The item as a stack, with the limit of where it is to lie.
static MorkStack stack_of(const ViewModel *vm, const ItemView *item, int count, bool in_pile) {
    const MorkKind *kind = &vm->kinds[item->kind];
    return (MorkStack){.kind = item->kind + 1u, .count = count, .limit = in_pile ? kind->pile : kind->stack};
}

static void remove_item(ViewModel *vm, Where where) {
    ContainerView *container = &vm->containers[where.container];
    if (container->layout != LAYOUT_GRID) {
        container->items[where.index] = (ItemView){0};
        return;
    }
    mork_inv_take(container->cells, grid_cells(container), container->width, container->items[where.index].id);
    container->item_count--;
    memmove(&container->items[where.index], &container->items[where.index + 1],
            (size_t)(container->item_count - where.index) * sizeof container->items[0]);
}

static void reduce(ViewModel *vm, Where where, int count) {
    ItemView *item = item_at(vm, where);
    item->count = (uint16_t)(item->count - count);
    if (item->count == 0) remove_item(vm, where);
}

// Takes `count` off the item at `from`: the item itself when that is all of it, else a new item.
static ItemView lift(ViewModel *vm, Where from, int count) {
    ItemView *source = item_at(vm, from);
    ItemView lifted = *source;
    if (count == source->count) {
        remove_item(vm, from);
    } else {
        source->count = (uint16_t)(source->count - count);
        lifted.id = fresh_id(vm);
        lifted.count = (uint16_t)count;
    }
    return lifted;
}

static bool merge(ViewModel *vm, Where from, ItemView *onto, int joins) {
    onto->count = (uint16_t)(onto->count + joins);
    reduce(vm, from, joins);
    return true;
}

static bool move_to_pile(ViewModel *vm, Where from, int count, int c) {
    ItemView *pile = &vm->containers[c].items[0];
    const ItemView *source = item_at(vm, from);
    MorkStack lying = pile->id ? stack_of(vm, pile, pile->count, true) : (MorkStack){0};
    MorkStack moving = stack_of(vm, source, count, true);
    int32_t joins;
    if (from.container == c || mork_stack_preview_pile(&lying, &moving, &joins) < 0) return false;
    if (pile->id) return merge(vm, from, pile, joins);
    *pile = lift(vm, from, joins);
    return true;
}

static bool move_to_slot(ViewModel *vm, Where from, int count, int c, int slot) {
    ItemView *target = &vm->containers[c].items[slot];
    ItemView *source = item_at(vm, from);
    const MorkKind *kind = &vm->kinds[source->kind];
    if (target == source) return false;
    if (target->id == 0) {
        if (count > (kind->stack > 0 ? kind->stack : 1) || !accepts(vm, c, slot, source)) return false;
        *target = lift(vm, from, count);
        return true;
    }
    // A slot holding a stack takes more of its kind as a pile pocket would, up to the stack limit.
    MorkStack lying = stack_of(vm, target, target->count, false), moving = stack_of(vm, source, count, false);
    int32_t joins;
    if (target->kind == source->kind && mork_stack_preview_pile(&lying, &moving, &joins) == MorkDrop_Merge) {
        return merge(vm, from, target, joins);
    }
    // Else two whole items in slots trade places.
    if (count != source->count || vm->containers[from.container].layout != LAYOUT_SLOTS
        || !accepts(vm, c, slot, source) || !accepts(vm, from.container, from.index, target)) {
        return false;
    }
    ItemView swapped = *target;
    *target = *source;
    *source = swapped;
    return true;
}

static bool move_to_cell(ViewModel *vm, Where from, int count, Place to) {
    ContainerView *grid = &vm->containers[to.container];
    const ItemView *source = item_at(vm, from);
    const MorkKind *kind = &vm->kinds[source->kind];
    // Another item lying on the cell it is dropped on, which it may join.
    Where under_at = {0};
    ItemView *lying = in_grid(grid, to.x, to.y)
                           && find_in(vm, to.container, grid->cells[to.y * grid->width + to.x], &under_at)
                           && grid->items[under_at.index].id != source->id
                       ? &grid->items[under_at.index]
                       : NULL;
    MorkStack moving = stack_of(vm, source, count, false);
    MorkStack under = lying ? stack_of(vm, lying, lying->count, false) : (MorkStack){0};
    // Its own cells do not stand in the way of a whole item moving within its grid.
    uint32_t id = count == source->count && from.container == to.container ? source->id : 0;
    int32_t joins;
    int32_t drop = mork_stack_preview_drop(grid->cells, grid_cells(grid), grid->width, id, to.x, to.y, kind->w, kind->h,
                                           to.rotated, &moving, lying ? &under : NULL, &joins);
    if (drop < 0) return false;
    if (drop == MorkDrop_Merge) return merge(vm, from, lying, joins);
    if (!accepts(vm, to.container, 0, source)) return false;
    ItemView lifted = lift(vm, from, count);
    return grid_put(vm, grid, lifted, to.x, to.y, to.rotated);
}

static bool move_item(ViewModel *vm, const Intent *intent) {
    Where from;
    Place to;
    if (!source_of(vm, intent->from, &from) || !target_of(vm, intent->to, &to)) return false;
    const ItemView *source = item_at(vm, from);
    const MorkKind *kind = &vm->kinds[source->kind];
    // Off a pile, a hand takes what one stack holds.
    bool off_pile = vm->containers[from.container].layout == LAYOUT_PILE;
    int all = off_pile && kind->stack < source->count ? kind->stack : source->count;
    int count = intent->count ? intent->count : all;
    if (count > source->count) return false;
    switch ((PlaceKind)to.kind) {
    case PLACE_PILE: return move_to_pile(vm, from, count, to.container);
    case PLACE_SLOT: return move_to_slot(vm, from, count, to.container, to.index);
    case PLACE_CELL: return move_to_cell(vm, from, count, to);
    case PLACE_NONE:
    case PLACE_ITEM: break;
    }
    return false;
}

// Makes a stack of `count` (half when 0) out of one, beside it in its container.
static bool split_stack(ViewModel *vm, Place at, int count) {
    Where where;
    if (!source_of(vm, at, &where)) return false;
    ContainerView *container = &vm->containers[where.container];
    ItemView *item = item_at(vm, where);
    int32_t take = count ? count : item->count / 2, left;
    if (container->layout == LAYOUT_PILE || mork_stack_split(item->count, take, &left) < 0) return false;
    ItemView part = *item;
    part.id = fresh_id(vm);
    part.count = (uint16_t)take;
    if (container->layout == LAYOUT_GRID) {
        const MorkKind *kind = &vm->kinds[item->kind];
        int32_t x, y, rotated;
        if (mork_inv_find_free(container->cells, grid_cells(container), container->width, kind->w, kind->h, 1, &x, &y,
                               &rotated) != 1) {
            return false;
        }
        item->count = (uint16_t)left;
        return grid_put(vm, container, part, x, y, rotated);
    }
    for (int s = 0; s < container->item_count; s++) {
        if (container->items[s].id != 0 || !accepts(vm, where.container, s, &part)) continue;
        item->count = (uint16_t)left;
        container->items[s] = part;
        return true;
    }
    return false;
}

static bool drop_item(ViewModel *vm, Place at) {
    Where where;
    if (!source_of(vm, at, &where)) return false;
    const ItemView *item = item_at(vm, where);
    if (item->opens >= 0) vm->containers[item->opens].open = false;
    if (vm->selected == item->id) vm->selected = 0;
    remove_item(vm, where);
    return true;
}

static bool use_item(ViewModel *vm, Place at) {
    Where where;
    if (!source_of(vm, at, &where)) return false;
    ItemCategory category = view_model_category_of(&vm->kinds[item_at(vm, where)->kind]);
    if (category != CATEGORY_FOOD && category != CATEGORY_MEDICAL) return false;
    int heal = category == CATEGORY_MEDICAL ? 25 : 10;
    vm->health = vm->health + heal > vm->health_max ? vm->health_max : vm->health + heal;
    reduce(vm, where, 1);
    return true;
}

static bool select_item(ViewModel *vm, Place at) {
    Where where;
    if (!source_of(vm, at, &where)) return false;
    vm->selected = item_at(vm, where)->id;
    return true;
}

static bool toggle_container(ViewModel *vm, int c) {
    Where holder;
    if (c < 0 || c >= CONTAINER_COUNT || !holder_of(vm, c, &holder) || !reachable(vm, c)) return false;
    vm->containers[c].open = !vm->containers[c].open;
    return true;
}

static bool apply(ViewModel *vm, const Intent *intent) {
    switch (intent->verb) {
    case INTENT_NONE: return false;
    case INTENT_MOVE_ITEM: return move_item(vm, intent);
    case INTENT_SPLIT_STACK: return split_stack(vm, intent->from, intent->count);
    case INTENT_DROP_ITEM: return drop_item(vm, intent->from);
    case INTENT_USE_ITEM: return use_item(vm, intent->from);
    case INTENT_SELECT_ITEM: return select_item(vm, intent->from);
    case INTENT_TOGGLE_CONTAINER: return toggle_container(vm, intent->container);
    }
    return false;
}

bool inventory_model_apply(ViewModel *vm, const Intent *intent) {
    // Applied to a draft, so that a step refused part-way leaves nothing half done.
    static ViewModel draft;
    draft = *vm;
    if (!apply(&draft, intent)) return false;
    *vm = draft;
    vm->revision++;
    return true;
}

void inventory_model_hold(ViewModel *vm, int hotbar_slot) {
    if (hotbar_slot < 0 || hotbar_slot >= vm->containers[CONTAINER_HOTBAR].item_count) return;
    vm->held = hotbar_slot;
    vm->revision++;
}
