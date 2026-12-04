#ifndef VIEW_MODEL_H
#define VIEW_MODEL_H

// What the client lets a UI script see. Scripts get a frozen copy each frame and never a handle
// back into the client.
typedef struct ViewModel {
    const char *player_name;
    int item_count;
} ViewModel;

#endif
