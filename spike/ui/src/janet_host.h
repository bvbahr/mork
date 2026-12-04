#ifndef JANET_HOST_H
#define JANET_HOST_H

#include <stdbool.h>

#include "janet.h"
#include "view_model.h"

// The Janet VM that runs one UI script. The script defines `(ui vm)`, which returns the frame's
// UI tree; the host owns the VM, the script's environment and the error state.

// Starts the VM and loads the script. A script that fails to load is not fatal: every frame then
// reports the load error instead of a tree.
void janet_host_init(const char *script_path);
void janet_host_shutdown(void);

// Calls the script's `ui` with `vm`. On success stores the tree, which stays alive until the next
// call, and returns true. On failure returns false and janet_host_error() says why.
bool janet_host_frame(const ViewModel *vm, Janet *tree);

// The last failure, as a NUL-terminated message; empty when the last frame succeeded.
const char *janet_host_error(void);

#endif
