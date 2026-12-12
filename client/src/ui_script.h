#ifndef MORK_CLIENT_UI_SCRIPT_H
#define MORK_CLIENT_UI_SCRIPT_H

#include <stdatomic.h>
#include <stddef.h>
#include <stdint.h>

#include "lua.h"
#include "lualib.h"
#include "ui_draw_list.h"
#include "ui_pool.h"
#include "ui_tree.h"
#include "ui_view_model.h"

/* The Luau VM that runs the UI script, on the one thread that calls these, except
   ui_script_interrupt. It keeps the VM safe for the client:
   - it allocates only from the heap it is given, through a UiPool;
   - the script sees only luau_env's globals;
   - what a frame keeps after its collection is held to a limit;
   - another thread bounds its time, interrupting it.
   A script stopped by a limit stays stopped for the run, showing why; one that merely raises an
   error is called again with the next view. The script returns {ui = function(view) ... end},
   whose result is the frame's tree (ui_tree.h). */

typedef struct UiScriptConfig {
    /* What the script is called in what is said of it. */
    const char *name;
    /* The script compiled, which a load reads and does not keep. */
    const char *bytecode;
    size_t bytecode_bytes;
    /* The selected language, copied into the VM during init. */
    const char *translations;
    /* Bytes the script may keep after a frame's collection. */
    size_t keeps_bytes;
    /* Globals beyond luau_env's, for the tests' own; nullptr for none. */
    const luaL_Reg *extra_globals;
} UiScriptConfig;

typedef struct UiScript {
    UiScriptConfig config;
    UiPool pool;
    lua_State *L;
    /* Where another thread's interrupt lands; the VM's interrupt callback finds it. */
    atomic_bool interrupt_requested;
    /* The callback raised the interrupt's error, which no call has reported yet. */
    bool interrupt_taken;
    /* The call an interrupt stopped; the supervisor reports it with the time it took. */
    const char *interrupted_in;
    /* Registry references to the script's `ui` and to its view of the model at `view_revision`. */
    int translations;
    int patterns;
    int ui;
    int view;
    uint64_t view_revision;
    UiTreeBuilder builder;
    bool stopped;
    char error[512];
} UiScript;

/* Starts the VM in `heap`; false, with ui_script_error saying why, when the heap cannot hold it. */
bool ui_script_init(UiScript *script, void *heap, size_t heap_bytes, const UiScriptConfig *config);

/* Stops the script at its next safe point. Callable from any thread. */
void ui_script_interrupt(UiScript *script);
/* Voids an interrupt meant for an earlier phase. Run as a phase begins, under the lock that decides
   whom an interrupt goes to. */
void ui_script_phase_begins(UiScript *script);

/* Runs the script's top level. */
void ui_script_load(UiScript *script);
/* Calls `ui` with `view` and builds its tree into `list`; false when there is no new list, for
   ui_script_error's reason or the caller's interrupt. */
bool ui_script_frame(UiScript *script, const UiViewModel *view, UiDrawList *list);
/* Collects, and stops the script if it keeps more than it may: a frame's last use of the VM. */
void ui_script_end_frame(UiScript *script);
/* Stops the script, whose `what` the caller interrupted after `cpu_ms` of CPU. */
void ui_script_overran(UiScript *script, const char *what, double cpu_ms);

bool ui_script_runnable(const UiScript *script);
/* The last failure; empty after a frame that built. */
const char *ui_script_error(const UiScript *script);

#endif
