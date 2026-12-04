#ifndef JANET_HOST_H
#define JANET_HOST_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <time.h>

#include "draw_list.h"
#include "view_model.h"

// The Janet VM that runs one UI script, on the calling thread; each thread that calls
// janet_host_init() has a host of its own. It keeps the VM safe for the client:
// - it allocates only from a block the caller hands over (script_pool);
// - the script sees only the audited whitelist (janet_env), sandboxed with every capability off;
// - the heap a frame keeps after its collection is held to a soft limit, and an exhausted block
//   throws the VM away.
// Time is the caller's to bound: it interrupts the VM from another thread and reports the
// overrun with janet_host_overran().
//
// A script stopped by a limit is parked: it shows its error until its file changes. A script
// that merely raises an error is called again next frame. The script defines `(ui vm)`, which
// returns the frame's UI tree.
//
// A stopped VM is not reset on the spot but at janet_host_settle(), which the caller runs where
// nothing may interrupt the VM: an interrupt sent while the VM's state is being replaced would
// race with the reset.

typedef struct JanetHostConfig {
    const char *script_path;
    void *block;              // owned by the caller; the host never frees it
    size_t block_size;
    size_t soft_limit;        // live bytes a frame may keep after its collection
    size_t max_source_bytes;
} JanetHostConfig;

void janet_host_init(const JanetHostConfig *config);
void janet_host_shutdown(void);

// Whether the script's file differs from the version last loaded or parked; `mtime` names the
// version on disk.
bool janet_host_script_changed(struct timespec *mtime);

// Replaces the VM with a fresh one, ready for a load.
void janet_host_fresh_vm(void);
// Runs version `mtime` of the script into the VM.
void janet_host_load(struct timespec mtime);
// Takes version `mtime` as stopped for `why`, without loading it.
void janet_host_park(struct timespec mtime, const char *why);

// Calls `ui` with `vm`, unless the script failed to load or is parked, and builds its tree into
// `list`. The tree is kept until the next frame's replaces it, for clicks on the list. False when
// there is no new list; janet_host_error() says why, unless the caller's interrupt stopped it.
bool janet_host_frame(const ViewModel *vm, DrawList *list);

// Collects garbage and holds what the script keeps to the soft limit: the frame's last use of
// the VM.
void janet_host_end_frame(void);

// Stops the script, whose `what` the caller interrupted after `cpu_ms` of CPU, past its budget.
void janet_host_overran(const char *what, double cpu_ms);

// Resets a VM that a limit stopped. Call outside any window in which the VM may be interrupted.
void janet_host_settle(void);

// Writes the intent a click on button `id` of the last built list emits; false when the button
// is gone or emits nothing.
bool janet_host_click(uint64_t id, char *intent, size_t size);

// The last failure, as a NUL-terminated message; empty when the last frame succeeded.
const char *janet_host_error(void);

// Bytes live in the script pool.
size_t janet_host_heap_live(void);

#endif
