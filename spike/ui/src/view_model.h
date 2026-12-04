#ifndef VIEW_MODEL_H
#define VIEW_MODEL_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

// What the client lets a UI script see. The render thread publishes it as plain data, which the
// script thread turns into a frozen Janet value whenever `revision` changes: no handle back into
// the client. Every container is listed flat; an item that is itself a container names the one
// it opens, so containers nest through items as they would in the game.

enum {
    VIEW_MODEL_NAME = 24,
    VIEW_MODEL_MAX_SLOTS = 40,
};

typedef enum {
    CONTAINER_HOTBAR,
    CONTAINER_EQUIPPED,
    CONTAINER_POCKETS,
    CONTAINER_BACKPACK,
    CONTAINER_POUCH,
    CONTAINER_COUNT,
} ContainerId;

typedef enum {
    CATEGORY_WEAPON,
    CATEGORY_TOOL,
    CATEGORY_FOOD,
    CATEGORY_MEDICAL,
    CATEGORY_MATERIAL,
    CATEGORY_CLOTHING,
    CATEGORY_CONTAINER,
    CATEGORY_COUNT,
} ItemCategory;

typedef struct ItemView {
    uint32_t id;               // 0 for an empty slot
    char name[VIEW_MODEL_NAME];
    uint16_t count, max_stack;
    float weight;              // of one, in kg
    float condition;           // 0 to 1
    uint8_t category;          // ItemCategory
    int8_t opens;              // the ContainerId it is, or -1
} ItemView;

typedef struct ContainerView {
    uint8_t columns, slot_count;
    bool open;                 // shown as a panel; the player's own are always shown
    ItemView slots[VIEW_MODEL_MAX_SLOTS];
} ContainerView;

typedef struct ItemPlace {
    int8_t container;          // ContainerId, or -1 for none
    int8_t index;
} ItemPlace;

typedef struct ViewModel {
    uint64_t revision;         // changes whenever anything below does
    char player_name[32];
    int health, health_max;
    int held;                  // the hotbar slot in hand
    ItemPlace selected;
    ContainerView containers[CONTAINER_COUNT];
} ViewModel;

// The names scripts know containers and categories by, as keywords.
const char *view_model_container_name(ContainerId id);
const char *view_model_category_name(ItemCategory category);
// The container named `name`, or -1.
int view_model_container_by_name(const char *name, size_t length);
int view_model_item_count(const ViewModel *vm);

#endif
