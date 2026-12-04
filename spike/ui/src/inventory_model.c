#include "inventory_model.h"

#include <string.h>

// --- the sample inventory ---------------------------------------------------------------------

typedef struct SampleItem {
    ContainerId container;
    int index;
    const char *name;
    int count, max_stack;
    float weight, condition;
    ItemCategory category;
    int opens;
} SampleItem;

static const struct {
    int columns, slots;
    bool open;
} layouts[CONTAINER_COUNT] = {
    [CONTAINER_HOTBAR] = {8, 8, true},
    [CONTAINER_EQUIPPED] = {5, 5, true},
    [CONTAINER_POCKETS] = {8, 40, true},
    [CONTAINER_BACKPACK] = {4, 16, false},
    [CONTAINER_POUCH] = {2, 4, false},
};

// Sample data, standing in for what a server would send.
static const SampleItem samples[] = {
    {CONTAINER_HOTBAR, 0, "Hatchet", 1, 1, 1.2f, 0.82f, CATEGORY_TOOL, -1},
    {CONTAINER_HOTBAR, 1, "Hunting knife", 1, 1, 0.3f, 0.64f, CATEGORY_WEAPON, -1},
    {CONTAINER_HOTBAR, 2, "Water bottle", 1, 1, 1.0f, 1.0f, CATEGORY_FOOD, -1},
    {CONTAINER_HOTBAR, 3, "Bandage", 5, 10, 0.05f, 1.0f, CATEGORY_MEDICAL, -1},
    {CONTAINER_HOTBAR, 4, "Torch", 2, 5, 0.4f, 0.9f, CATEGORY_TOOL, -1},
    {CONTAINER_HOTBAR, 5, "Canned beans", 3, 10, 0.4f, 1.0f, CATEGORY_FOOD, -1},
    {CONTAINER_HOTBAR, 7, "Flare", 2, 5, 0.2f, 1.0f, CATEGORY_TOOL, -1},
    {CONTAINER_EQUIPPED, 0, "Wool cap", 1, 1, 0.1f, 0.71f, CATEGORY_CLOTHING, -1},
    {CONTAINER_EQUIPPED, 1, "Field jacket", 1, 1, 1.6f, 0.55f, CATEGORY_CLOTHING, -1},
    {CONTAINER_EQUIPPED, 2, "Cargo trousers", 1, 1, 0.9f, 0.8f, CATEGORY_CLOTHING, -1},
    {CONTAINER_EQUIPPED, 3, "Hiking boots", 1, 1, 1.3f, 0.38f, CATEGORY_CLOTHING, -1},
    {CONTAINER_EQUIPPED, 4, "Backpack", 1, 1, 1.1f, 0.9f, CATEGORY_CONTAINER, CONTAINER_BACKPACK},
    {CONTAINER_POCKETS, 0, "Nails", 48, 99, 0.005f, 1.0f, CATEGORY_MATERIAL, -1},
    {CONTAINER_POCKETS, 1, "Rope", 2, 5, 0.6f, 0.9f, CATEGORY_MATERIAL, -1},
    {CONTAINER_POCKETS, 2, "Cloth", 12, 20, 0.05f, 1.0f, CATEGORY_MATERIAL, -1},
    {CONTAINER_POCKETS, 3, "Scrap metal", 7, 20, 0.3f, 1.0f, CATEGORY_MATERIAL, -1},
    {CONTAINER_POCKETS, 4, "Lighter", 1, 1, 0.05f, 0.4f, CATEGORY_TOOL, -1},
    {CONTAINER_POCKETS, 5, "Painkillers", 8, 20, 0.01f, 1.0f, CATEGORY_MEDICAL, -1},
    {CONTAINER_POCKETS, 6, "Apple", 4, 10, 0.15f, 0.7f, CATEGORY_FOOD, -1},
    {CONTAINER_POCKETS, 8, "Duct tape", 1, 5, 0.2f, 0.6f, CATEGORY_MATERIAL, -1},
    {CONTAINER_POCKETS, 9, "Batteries", 6, 12, 0.03f, 1.0f, CATEGORY_MATERIAL, -1},
    {CONTAINER_POCKETS, 10, "Antibiotics", 2, 10, 0.02f, 1.0f, CATEGORY_MEDICAL, -1},
    {CONTAINER_POCKETS, 11, "Wire", 14, 50, 0.02f, 1.0f, CATEGORY_MATERIAL, -1},
    {CONTAINER_POCKETS, 12, "Granola bar", 5, 10, 0.05f, 1.0f, CATEGORY_FOOD, -1},
    {CONTAINER_POCKETS, 13, "Matches", 30, 50, 0.001f, 1.0f, CATEGORY_TOOL, -1},
    {CONTAINER_POCKETS, 16, "Compass", 1, 1, 0.1f, 0.95f, CATEGORY_TOOL, -1},
    {CONTAINER_POCKETS, 17, "Screwdriver", 1, 1, 0.15f, 0.5f, CATEGORY_TOOL, -1},
    {CONTAINER_POCKETS, 18, "Crowbar", 1, 1, 2.0f, 0.88f, CATEGORY_WEAPON, -1},
    {CONTAINER_POCKETS, 19, "Pistol rounds", 24, 50, 0.01f, 1.0f, CATEGORY_WEAPON, -1},
    {CONTAINER_POCKETS, 20, "Revolver", 1, 1, 1.1f, 0.73f, CATEGORY_WEAPON, -1},
    {CONTAINER_POCKETS, 21, "Sewing kit", 1, 1, 0.2f, 0.5f, CATEGORY_TOOL, -1},
    {CONTAINER_POCKETS, 24, "Glue", 2, 5, 0.1f, 1.0f, CATEGORY_MATERIAL, -1},
    {CONTAINER_POCKETS, 25, "Fishing line", 1, 3, 0.05f, 1.0f, CATEGORY_MATERIAL, -1},
    {CONTAINER_POCKETS, 26, "Dried meat", 6, 10, 0.1f, 0.85f, CATEGORY_FOOD, -1},
    {CONTAINER_POCKETS, 27, "Splint", 1, 3, 0.3f, 1.0f, CATEGORY_MEDICAL, -1},
    {CONTAINER_BACKPACK, 0, "Sleeping bag", 1, 1, 2.2f, 0.66f, CATEGORY_CLOTHING, -1},
    {CONTAINER_BACKPACK, 1, "Pouch", 1, 1, 0.2f, 1.0f, CATEGORY_CONTAINER, CONTAINER_POUCH},
    {CONTAINER_BACKPACK, 2, "Canned tuna", 2, 10, 0.2f, 1.0f, CATEGORY_FOOD, -1},
    {CONTAINER_BACKPACK, 4, "Firewood", 6, 20, 0.8f, 1.0f, CATEGORY_MATERIAL, -1},
    {CONTAINER_BACKPACK, 5, "Purifier tablets", 10, 30, 0.01f, 1.0f, CATEGORY_MEDICAL, -1},
    {CONTAINER_BACKPACK, 6, "Wool socks", 2, 5, 0.1f, 0.9f, CATEGORY_CLOTHING, -1},
    {CONTAINER_BACKPACK, 8, "Cooking pot", 1, 1, 0.9f, 0.77f, CATEGORY_TOOL, -1},
    {CONTAINER_BACKPACK, 9, "Fuel can", 1, 1, 3.5f, 0.6f, CATEGORY_TOOL, -1},
    {CONTAINER_POUCH, 0, "Coins", 17, 99, 0.01f, 1.0f, CATEGORY_MATERIAL, -1},
    {CONTAINER_POUCH, 1, "Car keys", 1, 1, 0.05f, 1.0f, CATEGORY_TOOL, -1},
    {CONTAINER_POUCH, 3, "Old letter", 1, 1, 0.01f, 0.3f, CATEGORY_MATERIAL, -1},
};

enum { SAMPLE_COUNT = sizeof samples / sizeof samples[0] };

void inventory_model_seed(ViewModel *vm) {
    *vm = (ViewModel){
        .revision = 1,
        .player_name = "Ana",
        .health = 72,
        .health_max = 100,
        .held = 0,
        .selected = {-1, -1},
    };
    for (int c = 0; c < CONTAINER_COUNT; c++) {
        vm->containers[c].columns = (uint8_t)layouts[c].columns;
        vm->containers[c].slot_count = (uint8_t)layouts[c].slots;
        vm->containers[c].open = layouts[c].open;
    }
    for (int i = 0; i < SAMPLE_COUNT; i++) {
        const SampleItem *s = &samples[i];
        ItemView *item = &vm->containers[s->container].slots[s->index];
        *item = (ItemView){
            .id = (uint32_t)i + 1,
            .count = (uint16_t)s->count,
            .max_stack = (uint16_t)s->max_stack,
            .weight = s->weight,
            .condition = s->condition,
            .category = (uint8_t)s->category,
            .opens = (int8_t)s->opens,
        };
        strncpy(item->name, s->name, sizeof item->name - 1);
    }
}

// --- rules ------------------------------------------------------------------------------------

static bool player_owned(int container) {
    return container == CONTAINER_HOTBAR || container == CONTAINER_EQUIPPED || container == CONTAINER_POCKETS;
}

// Where the item that is container `c` lies; false when nothing holds it.
static bool holder_of(const ViewModel *vm, int c, ItemPlace *place) {
    for (int h = 0; h < CONTAINER_COUNT; h++) {
        const ContainerView *holder = &vm->containers[h];
        for (int s = 0; s < holder->slot_count; s++) {
            if (holder->slots[s].id != 0 && holder->slots[s].opens == c) {
                *place = (ItemPlace){(int8_t)h, (int8_t)s};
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
        ItemPlace holder;
        if (!holder_of(vm, c, &holder)) return false;
        c = holder.container;
    }
    return false;
}

// Whether the player can reach container `c`: their own, or one held by one they can reach.
static bool reachable(const ViewModel *vm, int c) {
    for (int depth = 0; depth < CONTAINER_COUNT; depth++) {
        if (player_owned(c)) return true;
        ItemPlace holder;
        if (!holder_of(vm, c, &holder)) return false;
        c = holder.container;
    }
    return false;
}

static ItemView *item_at(ViewModel *vm, ItemPlace place) {
    if (place.container < 0 || place.container >= CONTAINER_COUNT || !reachable(vm, place.container)) return NULL;
    ContainerView *container = &vm->containers[place.container];
    if (place.index < 0 || place.index >= container->slot_count) return NULL;
    return &container->slots[place.index];
}

// Whether `item` may lie at `place`: equipped slots take clothing, the last a container; and no
// container may go inside itself.
static bool accepts(const ViewModel *vm, ItemPlace place, const ItemView *item) {
    if (item->id == 0) return true;
    if (place.container == CONTAINER_EQUIPPED) {
        ItemCategory wanted = place.index == 4 ? CATEGORY_CONTAINER : CATEGORY_CLOTHING;
        if (item->category != wanted) return false;
    }
    return item->opens < 0 || !inside(vm, place.container, item->opens);
}

static bool move_item(ViewModel *vm, ItemPlace from, ItemPlace to) {
    ItemView *source = item_at(vm, from);
    ItemView *target = item_at(vm, to);
    if (!source || !target || source == target || source->id == 0) return false;
    if (target->id != 0 && source->max_stack > 1 && strcmp(source->name, target->name) == 0) {
        int room = target->max_stack - target->count;
        if (room <= 0) return false;
        int moved = source->count < room ? source->count : room;
        target->count = (uint16_t)(target->count + moved);
        source->count = (uint16_t)(source->count - moved);
        if (source->count == 0) *source = (ItemView){0};
        return true;
    }
    if (!accepts(vm, to, source) || !accepts(vm, from, target)) return false;
    ItemView swapped = *target;
    *target = *source;
    *source = swapped;
    return true;
}

static bool split_stack(ViewModel *vm, ItemPlace at) {
    ItemView *item = item_at(vm, at);
    if (!item || item->count < 2) return false;
    ContainerView *container = &vm->containers[at.container];
    for (int s = 0; s < container->slot_count; s++) {
        ItemView *free_slot = &container->slots[s];
        if (free_slot->id != 0) continue;
        *free_slot = *item;
        free_slot->id = item->id + 1000;  // a new stack is a new item
        free_slot->count = item->count / 2;
        item->count = (uint16_t)(item->count - free_slot->count);
        return true;
    }
    return false;
}

static bool drop_item(ViewModel *vm, ItemPlace at) {
    ItemView *item = item_at(vm, at);
    if (!item || item->id == 0) return false;
    if (item->opens >= 0) vm->containers[item->opens].open = false;
    *item = (ItemView){0};
    return true;
}

static bool use_item(ViewModel *vm, ItemPlace at) {
    ItemView *item = item_at(vm, at);
    if (!item || item->id == 0) return false;
    if (item->category != CATEGORY_FOOD && item->category != CATEGORY_MEDICAL) return false;
    int heal = item->category == CATEGORY_MEDICAL ? 25 : 10;
    vm->health = vm->health + heal > vm->health_max ? vm->health_max : vm->health + heal;
    if (--item->count == 0) *item = (ItemView){0};
    return true;
}

static bool toggle_container(ViewModel *vm, int c) {
    if (c < 0 || c >= CONTAINER_COUNT || player_owned(c) || !reachable(vm, c)) return false;
    vm->containers[c].open = !vm->containers[c].open;
    return true;
}

bool inventory_model_apply(ViewModel *vm, const Intent *intent) {
    bool changed = false;
    switch (intent->verb) {
    case INTENT_NONE: break;
    case INTENT_MOVE_ITEM: changed = move_item(vm, intent->from, intent->to); break;
    case INTENT_SPLIT_STACK: changed = split_stack(vm, intent->from); break;
    case INTENT_DROP_ITEM: changed = drop_item(vm, intent->from); break;
    case INTENT_USE_ITEM: changed = use_item(vm, intent->from); break;
    case INTENT_SELECT_SLOT:
        changed = item_at(vm, intent->from) != NULL;
        if (changed) vm->selected = intent->from;
        break;
    case INTENT_TOGGLE_CONTAINER: changed = toggle_container(vm, intent->container); break;
    }
    if (changed) vm->revision++;
    return changed;
}

void inventory_model_hold(ViewModel *vm, int hotbar_slot) {
    if (hotbar_slot < 0 || hotbar_slot >= vm->containers[CONTAINER_HOTBAR].slot_count) return;
    vm->held = hotbar_slot;
    vm->revision++;
}
