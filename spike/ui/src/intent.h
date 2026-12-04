#ifndef INTENT_H
#define INTENT_H

#include <stdbool.h>
#include <stdint.h>

// An intent a UI script emitted, as far as the client's model understands it. The script thread
// reads it out of the script's value; the render thread applies it, as a server would. Anything
// the model does not know is still printed, but not applied.
typedef enum {
    INTENT_NONE,
    INTENT_MOVE_ITEM,         // [:intent :move-item {:from place :to place :count n}]
    INTENT_QUICK_MOVE,        // [:intent :quick-move {:at place}]: to the other side, wherever is quickest
    INTENT_CANCEL_MOVES,      // [:intent :cancel-moves {}]
    INTENT_SPLIT_STACK,       // [:intent :split-stack {:at place :count n}]
    INTENT_DROP_ITEM,         // [:intent :drop-item {:at place}]
    INTENT_USE_ITEM,          // [:intent :use-item {:at place}]
    INTENT_SELECT_ITEM,       // [:intent :select-item {:at place}]
    INTENT_TOGGLE_CONTAINER,  // [:intent :toggle-container {:id :backpack}]
    INTENT_FIND,              // [:intent :find {:text "sh"}]: what the player looks for
} IntentVerb;

// Where an item is, or is to go.
typedef enum {
    PLACE_NONE,
    PLACE_SLOT,   // [:hotbar 3]: a slot of a slotted container
    PLACE_ITEM,   // {:item 12}: wherever item 12 lies
    PLACE_CELL,   // {:grid :pockets :x 1 :y 0 :rotated true}: a footprint's top-left in a grid
    PLACE_PILE,   // {:pile :floor}: a pile, which takes an item onto a row of its kind or a new one
    PLACE_INTO,   // {:into :crate}: wherever in the container it goes, decided when it gets there
} PlaceKind;

typedef struct Place {
    uint8_t kind;             // PlaceKind
    int8_t container;         // slot, cell, pile and into
    int8_t index;             // slot
    int8_t x, y;              // cell
    bool rotated;             // cell
    uint32_t item;            // item
} Place;

enum { INTENT_MAX_TEXT = 32 };

typedef struct Intent {
    IntentVerb verb;
    Place from;               // :from, or :at
    Place to;
    int count;                // :count; 0 when left out: all of a move, half of a split
    int8_t container;         // :id of a container
    char text[INTENT_MAX_TEXT];  // :text, NUL-terminated
} Intent;

#endif
