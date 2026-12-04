#ifndef INVENTORY_MODEL_H
#define INVENTORY_MODEL_H

#include "intent.h"
#include "view_model.h"

// The spike's stand-in for the server: a player's containers, seeded with sample items of the
// kinds the content defines, and the rules that apply a UI's intents to them. Where items fit and
// how stacks merge is the core's to say, and so is how long moving takes; this keeps the books.
// A real client sends intents on and waits for the server's next state; this one answers at once
// so the UI can be judged moving.
//
// Moves take time: each is queued, done one after another, and checked again when it lands, as
// the world may have changed meanwhile. Times are on clock_seconds.

// Reads the content from `content_path` and lays out the samples; false, having said why on
// stderr, when the content is refused.
bool inventory_model_seed(ViewModel *vm, const char *content_path);
// Applies `intent` whole at time `now`; false, the model unchanged, when it refused it.
bool inventory_model_apply(ViewModel *vm, const Intent *intent, double now);
// Lands the moves due by `now`.
void inventory_model_tick(ViewModel *vm, double now);
void inventory_model_hold(ViewModel *vm, int hotbar_slot);

#endif
