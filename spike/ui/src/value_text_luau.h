#ifndef VALUE_TEXT_LUAU_H
#define VALUE_TEXT_LUAU_H

#include <stddef.h>

#include "lua.h"

// Writes the script value at stack index `index` as Luau source text into `out`, for logs and
// intents, at a cost bounded by `size` whatever the value (see text_writer.h). It allocates
// nothing in the script's memory but stack room, which it asks for first, so it is safe on a VM
// near its memory cap; it never runs script code, reading raw. A cut value ends in "...".
void value_text_luau(lua_State *L, int index, char *out, size_t size);

#endif
