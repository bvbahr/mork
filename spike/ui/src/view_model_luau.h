#ifndef VIEW_MODEL_LUAU_H
#define VIEW_MODEL_LUAU_H

#include <stdbool.h>

#include "intent.h"
#include "lua.h"
#include "view_model.h"

// The view model as a read-only Luau table, so a script cannot mutate what it is shown; its shape
// is ui/types.d.luau's `ViewModel`, which is what a script's author types against. An empty slot of
// a container of slots is `false`, as a Luau array cannot hold a nil.
// Pushes the table; allocates in the script's memory, so call it in a protected call.
void view_model_luau_push(lua_State *L, const ViewModel *vm);

// Reads an intent the client's model knows out of the script value at `index`; false for anything
// else. Its shape is ui/types.d.luau's `Intent`. It pushes strings to look fields up by, so call it
// in a protected call.
bool intent_read_luau(lua_State *L, int index, Intent *out);

#endif
