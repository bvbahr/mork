// The implementations of the sokol headers the client uses, compiled with third-party flags.
#define SOKOL_IMPL
// The client's main picks a window or a headless run, so sokol_app runs only when asked.
#define SOKOL_NO_ENTRY
#include "sokol_log.h"
#include "sokol_app.h"
#include "sokol_gfx.h"
#include "sokol_glue.h"
#include "sokol_time.h"
