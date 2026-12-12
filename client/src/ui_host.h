#ifndef MORK_CLIENT_UI_HOST_H
#define MORK_CLIENT_UI_HOST_H

#include <stddef.h>
#include <stdint.h>

#include "lualib.h"
#include "ui_draw_list.h"
#include "ui_view_model.h"

/* The UI script on a thread of its own, and the main thread's side of it (D-XWZZ4ZLC54CTEBWR): the
   main thread posts the view model and draws the latest list, and never waits on the script, which
   may be stuck or descheduled at any point. Everything lives in one block the caller sizes and
   owns, so after start the host allocates nothing.

   The main thread is also the script's supervisor. It judges the script's CPU over a window of
   frames, lending a frame the budget earlier frames left unused, and interrupts a phase that runs
   past its allowance. A script that ignores its interrupt for the grace that follows, stuck in a
   C call, is abandoned: its thread is left to run at the lowest priority, the last list it drew
   stays up greyed out, and its block is never the client's again. */

typedef struct UiHostConfig {
    const char *script_name;
    /* The script compiled (ui_host_compile), copied into the block. */
    const char *bytecode;
    size_t bytecode_bytes;
    /* The settings' translations, copied into the VM before start returns. */
    const char *translations;
    size_t script_heap_bytes;
    size_t script_keeps_bytes;
    uint64_t frame_budget_ns;
    uint32_t window_frames;
    uint64_t load_budget_ns;
    uint64_t grace_ns;
    /* Globals beyond luau_env's, for the tests' own; nullptr for none. */
    const luaL_Reg *extra_globals;
} UiHostConfig;

/* Compiles a script's text into bytecode, which the caller frees with ui_host_free_bytecode once
   the host has started. Text that does not compile compiles to its error, which the load reports.
   This allocates, so it runs before the client's blocks freeze. */
char *ui_host_compile(const char *source, size_t source_bytes, size_t *bytecode_bytes);
void ui_host_free_bytecode(char *bytecode);

typedef struct UiHost UiHost;

/* The bytes of the block a host with `config` lives in, aligned at UI_HOST_ALIGNMENT, of which
   they are a multiple, so that what follows the host in a block is aligned too. Zero on overflow. */
size_t ui_host_footprint(const UiHostConfig *config);
constexpr size_t UI_HOST_ALIGNMENT = 64;

/* Starts the host in `block`, its thread loading the script. Nullptr, with `why` written, when
   the block is too small or the thread will not start. */
UiHost *ui_host_start(void *block, size_t bytes, const UiHostConfig *config, char *why, size_t why_bytes);

/* Judges the script's thread, then hands it `view`, which it runs `ui` on unless it already has. */
void ui_host_post(UiHost *host, const UiViewModel *view);

typedef struct UiHostView {
    /* The latest list; empty before the first. */
    const UiDrawList *list;
    /* Drawn greyed out, its buttons asking for nothing: the script is stopped or failing. */
    bool disabled;
    /* Why, for the player; empty when nothing is wrong. */
    const char *error;
    /* The CPU of the script frames finished since the last view, for the script's timing. */
    uint32_t frames;
    uint64_t frame_cpu_ns[MORK_UI_MAX_WINDOW_FRAMES];
} UiHostView;

/* What to draw this frame. Main thread only. */
UiHostView ui_host_view(UiHost *host);

/* Ends the thread, waiting `wait_ms` for it. False when it did not end and was abandoned: the
   block stays the thread's for the rest of the process. */
bool ui_host_stop(UiHost *host, uint32_t wait_ms);

/* Bytes the script's heap holds, as of its last frame. */
size_t ui_host_script_live(const UiHost *host);

#endif
