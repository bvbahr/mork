#ifndef INTENT_H
#define INTENT_H

#include "view_model.h"

// An intent a UI script emitted, as far as the client's model understands it. The script thread
// reads it out of the script's value; the render thread applies it, as a server would. Anything
// the model does not know is still printed, but not applied.
typedef enum {
    INTENT_NONE,
    INTENT_MOVE_ITEM,         // [:intent :move-item {:from place :to place}]
    INTENT_SPLIT_STACK,       // [:intent :split-stack {:at place}]
    INTENT_DROP_ITEM,         // [:intent :drop-item {:at place}]
    INTENT_USE_ITEM,          // [:intent :use-item {:at place}]
    INTENT_SELECT_SLOT,       // [:intent :select-slot {:at place}]
    INTENT_TOGGLE_CONTAINER,  // [:intent :toggle-container {:id :backpack}]
} IntentVerb;

// A place is [:container index], e.g. [:pockets 3].
typedef struct Intent {
    IntentVerb verb;
    ItemPlace from;           // :from, or :at
    ItemPlace to;
    int8_t container;         // :id of a container
} Intent;

#endif
