#ifndef UI_EVENT_H
#define UI_EVENT_H

#include <stdbool.h>
#include <stdint.h>

// What the player did to a drawn list, by node id: the render thread sees it, the script thread
// maps it to the script's value for that node.
typedef enum {
    UI_EVENT_CLICK,         // `id` was clicked: its :on-click
    UI_EVENT_DOUBLE_CLICK,  // `id` was clicked twice: its :on-double-click; its first click was a click
    UI_EVENT_DROP,          // `id` was dragged onto `target`: the target's :on-drop, called with the :drag of `id`
    UI_EVENT_CHANGE,        // `id`'s text became `text`: its :on-change, called with it
} UiEventKind;

enum { UI_EVENT_MAX_TEXT = 32 };

typedef enum {
    UI_DROP_ON_SLOT,
    UI_DROP_IN_GRID,  // `x`, `y` and `rotated` say where the footprint's top-left lands
    UI_DROP_ON_PILE,
} UiDropPlace;

// Where a drop lands and how much of the dragged item goes.
typedef struct UiDrop {
    int32_t count;
    uint8_t place;   // UiDropPlace
    int8_t x, y;
    bool rotated;
} UiDrop;

typedef struct UiEvent {
    UiEventKind kind;
    uint64_t id;
    uint64_t target;
    int64_t at_ns;   // when the render thread saw it, on clock_wall_ns
    UiDrop drop;
    char text[UI_EVENT_MAX_TEXT];  // NUL-terminated
} UiEvent;

#endif
