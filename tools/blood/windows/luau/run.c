#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "luau_env.h"

/* Runs `source` in a fresh VM with mork's globals. Writes what it returns, or the words of its
   error, into `out` and returns their length; `*ran` says which of the two it was. */
size_t probe_luau(const uint8_t *source, size_t source_len, uint8_t *bytes, size_t cap, bool *ran)
{
    char *out = (char *)bytes;
    *ran = false;
    lua_State *L = luaL_newstate();
    if (L == nullptr) {
        return (size_t)snprintf(out, cap, "no memory for a VM");
    }
    luau_env_install(L, nullptr);
    lua_CompileOptions options = *luau_env_compile_options();
    size_t code_len = 0;
    char *code = luau_compile((const char *)source, source_len, &options, &code_len);
    if (code != nullptr && luau_load(L, "=probe", code, code_len, 0) == 0) {
        *ran = lua_pcall(L, 0, 1, 0) == 0;
    }
    free(code);
    const char *words = lua_tostring(L, -1);
    const int len = snprintf(out, cap, "%s", words != nullptr ? words : "no words");
    lua_close(L);
    return (size_t)len < cap ? (size_t)len : cap - 1;
}
