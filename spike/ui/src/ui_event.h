#ifndef UI_EVENT_H
#define UI_EVENT_H

#include <stdint.h>

// What the player did to a drawn list, by node id: the render thread sees it, the script thread
// maps it to the script's value for that node.
typedef enum {
    UI_EVENT_CLICK,  // `id` was clicked: its :on-click
    UI_EVENT_DROP,   // `id` was dragged onto `target`: the target's :on-drop, called with the :drag of `id`
} UiEventKind;

typedef struct UiEvent {
    UiEventKind kind;
    uint64_t id;
    uint64_t target;
    int64_t at_ns;   // when the render thread saw it, on clock_wall_ns
} UiEvent;

#endif
