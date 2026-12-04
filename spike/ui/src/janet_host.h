#ifndef JANET_HOST_H
#define JANET_HOST_H

#include <stdbool.h>
#include <stddef.h>

#include "janet.h"
#include "view_model.h"

// The Janet VM that runs one UI script, kept safe for the client:
// - it allocates only from a block the client hands over (script_pool);
// - the script sees only the audited whitelist (janet_env), sandboxed with every capability off;
// - a watchdog interrupts a call that runs past its budget;
// - crossing the soft memory limit interrupts, and a heap still over it after a collection, or
//   an exhausted block, throws the VM away.
// A script stopped that way is parked: it shows its error until its file changes. A script that
// merely raises an error is called again next frame. The script defines `(ui vm)`, which returns
// the frame's UI tree; the file is reloaded into a fresh VM whenever it changes.

typedef struct JanetHostConfig {
    void *block;           // owned by the client; the host never frees it
    size_t block_size;
    size_t soft_limit;     // live script bytes past which a call is interrupted
    double frame_budget_ms;
    double load_budget_ms;
} JanetHostConfig;

void janet_host_init(const char *script_path, const JanetHostConfig *config);
void janet_host_shutdown(void);

// Reloads the script into a fresh VM when its file changed since the last load, whatever became
// of that load; the first call loads it.
void janet_host_reload_if_changed(void);

// Calls `ui` with `vm`, unless the script failed to load or is parked. On success stores the
// tree, which stays alive until janet_host_end_frame(), and returns true. On failure returns
// false and janet_host_error() says why.
bool janet_host_frame(const ViewModel *vm, Janet *tree);

// Formats a value from this frame's tree, such as an intent, into `out`; false when the VM had to
// be thrown away while formatting.
bool janet_host_describe(Janet value, char *out, size_t size);

// Releases the frame's tree and collects garbage, as the frame's last use of the VM.
void janet_host_end_frame(void);

// The last failure, as a NUL-terminated message; empty when the last frame succeeded.
const char *janet_host_error(void);

// Bytes live in the script pool.
size_t janet_host_heap_live(void);

#endif
