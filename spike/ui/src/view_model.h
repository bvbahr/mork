#ifndef VIEW_MODEL_H
#define VIEW_MODEL_H

// What the client lets a UI script see. The render thread publishes it as plain data, which the
// script thread copies into a frozen Janet value each frame: no handle back into the client.
typedef struct ViewModel {
    char player_name[32];
    int item_count;
} ViewModel;

#endif
