/* Forced into every Luau source the client builds, as Luau's own LUAU_EXTERN_C option does: the
   client calls Luau from C, and luaL_error must unwind by longjmp, as a C++ exception cannot
   cross the client's C frames. */
#define LUA_USE_LONGJMP 1
#define LUA_API extern "C"
#define LUACODE_API extern "C"
