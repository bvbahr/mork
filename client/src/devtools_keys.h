#ifndef MORK_CLIENT_DEVTOOLS_KEYS_H
#define MORK_CLIENT_DEVTOOLS_KEYS_H

#include <stdint.h>

#include "mork_core.h"
#include "ui_draw_list.h"
#include "ui_view_model.h"

/* Routes a key press to a devtools tool's intent while the panel is open. Tool keys are live only
   while the panel holds the input, so they may overlap game bindings (the walk, the kit); while
   closed, every key passes through untouched. A tool the server does not admit still claims its
   key while the panel is open, and asks for nothing. */

/* The intent `key_code` raises for `devtools` and `shown`, or UI_INTENT_NONE when the panel is
   closed, devtools are disabled, no tool binds `key_code`, or the server does not admit that
   tool's mode. When `matched` is non-null, `*matched` is true whenever an open panel's tool claims
   `key_code` (admitted or denied), so the caller consumes the event before the UI and the walk. */
UiAsk devtools_key_ask(const MorkDevtools *devtools, const UiDevtools *shown, uint32_t key_code, bool *matched);

#endif
