#ifndef SCRIPT_HOST_H
#define SCRIPT_HOST_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <time.h>

#include "draw_list.h"
#include "intent.h"
#include "ui_event.h"
#include "view_model.h"

// The VM that runs one UI script, on the calling thread; each thread that calls
// script_host_init() has a host of its own. Janet and Luau each implement this header, and one
// is linked in. It keeps the VM safe for the client:
// - it allocates only from a block the caller hands over (script_pool);
// - the script sees only an audited whitelist, sandboxed with every capability off;
// - the heap a frame keeps after its collection is held to a soft limit, and an exhausted block
//   throws the VM away.
// Time is the caller's to bound: it interrupts the VM from another thread and reports the
// overrun with script_host_overran().
//
// A script stopped by a limit is parked: it shows its error until its file changes. A script
// that merely raises an error is called again next frame. The script defines `(ui vm)`, which
// returns the frame's UI tree.
//
// A stopped VM is not reset on the spot but at script_host_settle(), which the caller runs where
// nothing may interrupt the VM: an interrupt sent while the VM's state is being replaced would
// race with the reset.

// The extension of the host's scripts, which the client's defaults follow.
#ifdef MORK_UI_LUAU
#define SCRIPT_HOST_EXTENSION "luau"
#else
#define SCRIPT_HOST_EXTENSION "janet"
#endif

typedef struct ScriptHostConfig {
    const char *script_path;
    void *block;              // owned by the caller; the host never frees it
    size_t block_size;
    size_t soft_limit;        // live bytes a frame may keep after its collection
    size_t max_source_bytes;
} ScriptHostConfig;

void script_host_init(const ScriptHostConfig *config);
void script_host_shutdown(void);

// What another thread interrupts a running script by; valid from script_host_init() to
// script_host_shutdown(), whatever VM replaces the script's meanwhile.
typedef struct ScriptInterrupt ScriptInterrupt;
ScriptInterrupt *script_host_interrupt_handle(void);
// Stops the script at its next safe point. Callable from any thread.
void script_host_interrupt(ScriptInterrupt *handle);
// Voids an interrupt that no call took, which was meant for an earlier phase. The caller runs it as
// a phase begins, under the lock that decides whom an interrupt goes to: one call in a phase must
// not wipe an interrupt that landed between two of them.
void script_host_phase_begins(void);

// Whether the script's file differs from the version last loaded or parked; `mtime` names the
// version on disk.
bool script_host_script_changed(struct timespec *mtime);

// Replaces the VM with a fresh one, ready for a load.
void script_host_fresh_vm(void);
// Runs version `mtime` of the script into the VM.
void script_host_load(struct timespec mtime);
// Takes version `mtime` as stopped for `why`, without loading it.
void script_host_park(struct timespec mtime, const char *why);
// Whether the script is loaded and may run.
bool script_host_runnable(void);

// Where a frame's CPU time went, in nanoseconds: making the script's view of a changed model,
// running `ui`, and building its tree into the draw list.
typedef struct ScriptHostTimes {
    int64_t view_model_ns, call_ns, build_ns;
} ScriptHostTimes;

// Calls `ui` with `vm`, unless the script failed to load, is parked or was interrupted this
// frame, and builds its tree into `list`. The tree is kept until the next frame's replaces it, for
// events on the list. False when there is no new list; script_host_error() says why, unless the
// caller's interrupt stopped it. `times` says where the frame's time went.
bool script_host_frame(const ViewModel *vm, DrawList *list, ScriptHostTimes *times);

// Collects garbage and holds what the script keeps to the soft limit: the frame's last use of
// the VM.
void script_host_end_frame(void);

// Stops the script, whose `what` the caller interrupted after `cpu_ms` of CPU, past its budget.
void script_host_overran(const char *what, double cpu_ms);

// Resets a VM that a limit stopped. Call outside any window in which the VM may be interrupted.
void script_host_settle(void);

// What an event made the script emit.
typedef struct Emitted {
    char text[1024];   // the script's value, as its language's source
    bool understood;   // the client's model knows it as `intent`
    Intent intent;
} Emitted;

// Maps `event` on the last built list to what the script emits for it: a click's :on-click as
// it stands, or what a drop's :on-drop returns when called with the dragged slot's :drag. False
// when the node is gone or it emits nothing. A drop runs script code: call it only in a window in
// which the caller may interrupt the VM.
bool script_host_input(const UiEvent *event, Emitted *out);

// The last failure, as a NUL-terminated message; empty when the last frame succeeded.
const char *script_host_error(void);

// Bytes live in the script pool, the VM's own standard library and boot state included: what the
// language costs in memory, to compare hosts by.
size_t script_host_heap_live(void);

#endif
