#ifndef VIEW_MODEL_H
#define VIEW_MODEL_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "intent.h"
#include "mork_ui_core.h"

// What the client lets a UI script see. The render thread publishes it as plain data, which the
// script thread turns into a frozen Janet value whenever `revision` changes: no handle back into
// the client. Every container is listed flat; an item that is itself a container names the one
// it opens, so containers nest through items as they would in the game.
//
// What a kind of item is (its name, footprint and stack limits) is content, read once into
// `kinds`; an item is an instance of a kind with what is its own: its count and condition. How
// long handling things takes is content too.

enum {
    VIEW_MODEL_MAX_KINDS = 64,
    VIEW_MODEL_MAX_ITEMS = 48,   // in one container
    VIEW_MODEL_MAX_CELLS = 64,   // in one grid
    VIEW_MODEL_MAX_MOVES = 8,    // queued at once
};

typedef enum {
    CONTAINER_HOTBAR,
    CONTAINER_EQUIPPED,
    CONTAINER_POCKETS,
    CONTAINER_BACKPACK,
    CONTAINER_FLOOR,   // within reach: what lies at the player's feet
    CONTAINER_CRATE,   // within reach: a piece of furniture
    CONTAINER_COUNT,
} ContainerId;

// How a container holds what it holds.
typedef enum {
    LAYOUT_SLOTS,  // numbered slots of one item or stack each, whatever its size
    LAYOUT_GRID,   // cells that items cover by their footprints
    LAYOUT_PILE,   // no cells: rows of one stack each, up to its kind's pile limit
} ContainerLayout;

typedef enum {
    CATEGORY_WEAPON,
    CATEGORY_AMMO,
    CATEGORY_TOOL,
    CATEGORY_FOOD,
    CATEGORY_MEDICAL,
    CATEGORY_MATERIAL,
    CATEGORY_CLOTHING,
    CATEGORY_CONTAINER,
    CATEGORY_COUNT,
} ItemCategory;

typedef struct ItemView {
    uint32_t id;               // 0 for none
    uint16_t kind;             // into ViewModel.kinds
    uint16_t count;
    float condition;           // 0 to 1
    int8_t opens;              // the ContainerId it is, or -1
    int8_t x, y;               // in a grid: its top-left cell, read back from the cells
    bool rotated;              // in a grid: lying turned a quarter
} ItemView;

typedef struct ContainerView {
    uint8_t layout;            // ContainerLayout
    uint8_t columns;           // slots: how many to a row
    uint8_t width, height;     // grid: its size in cells
    uint8_t item_count;        // slots: the slots; grid and pile: the items listed
    uint8_t capacity;          // pile: the most rows it holds
    bool open;                 // shown as a panel; the player's own are always shown
    ItemView items[VIEW_MODEL_MAX_ITEMS];  // slots: by slot; grid: as listed; pile: its rows
    uint32_t cells[VIEW_MODEL_MAX_CELLS];  // grid: the id of the item covering each, rows `width` long
} ContainerView;

// Why a container cannot take an item, as scripts know the reasons by keyword.
typedef enum {
    REFUSAL_NONE,
    REFUSAL_OUT_OF_REACH,
    REFUSAL_NOT_WORN_THERE,   // worn slots take only what is worn in them
    REFUSAL_SLOT_TAKEN,       // its worn slot holds something else
    REFUSAL_INSIDE_ITSELF,    // a bag cannot go into itself, or into what it holds
    REFUSAL_NO_ROOM,
    REFUSAL_COUNT,
} Refusal;

// Where the selected item could go: a container, and how long moving it there takes, or why it
// cannot go there.
typedef struct MoveOption {
    int8_t container;
    uint8_t refusal;           // Refusal
    float seconds;
} MoveOption;

// A move under way or waiting its turn. Moving takes time, and one thing is handled at a time.
typedef struct MoveJob {
    Intent intent;             // the move, its item named by id; where it lands is checked on arrival
    int8_t from, to;           // containers
    double started;            // on clock_seconds; set once it is the first, under way
    float seconds;             // how long it takes
} MoveJob;

typedef struct ViewModel {
    uint64_t revision;         // changes whenever anything below does
    // When the model was last changed by time passing or an intent, on clock_seconds: what the
    // time scripts see a move's progress at, which the draw lists made from it carry on.
    double time;
    char player_name[32];
    int health, health_max;
    int held;                  // the hotbar slot in hand
    uint32_t selected;         // an item id, or 0
    char find[INTENT_MAX_TEXT];  // what the player looks for; scripts decide what matches
    int kind_count;
    MorkKind kinds[VIEW_MODEL_MAX_KINDS];
    MorkHandling handling;
    ContainerView containers[CONTAINER_COUNT];
    int option_count;
    MoveOption options[CONTAINER_COUNT];  // for the selected item: every container but its own
    int move_count;
    MoveJob moves[VIEW_MODEL_MAX_MOVES];  // the first is under way
} ViewModel;

// The names scripts know containers and categories by, as keywords.
const char *view_model_container_name(ContainerId id);
const char *view_model_category_name(ItemCategory category);
const char *view_model_refusal_name(Refusal refusal);
// The container named `name`, or -1.
int view_model_container_by_name(const char *name, size_t length);
// The category a kind names, or CATEGORY_COUNT for none known.
ItemCategory view_model_category_of(const MorkKind *kind);
int view_model_item_count(const ViewModel *vm);

#endif
