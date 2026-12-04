#ifndef INVENTORY_MODEL_H
#define INVENTORY_MODEL_H

#include "intent.h"
#include "view_model.h"

// The spike's stand-in for the server: a player's containers, seeded with sample items, and the
// rules that apply a UI's intents to them. A real client sends intents on and waits for the
// server's next state; this one answers at once so the UI can be judged moving.

void inventory_model_seed(ViewModel *vm);
// Applies `intent`; false when the model refused it.
bool inventory_model_apply(ViewModel *vm, const Intent *intent);
void inventory_model_hold(ViewModel *vm, int hotbar_slot);

#endif
