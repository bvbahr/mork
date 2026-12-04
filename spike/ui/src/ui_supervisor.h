#ifndef UI_SUPERVISOR_H
#define UI_SUPERVISOR_H

#include <stdbool.h>
#include <stdio.h>

#include "draw_list.h"
#include "script_worker.h"
#include "view_model.h"

// The render thread's side of one UI script: it owns the script thread (script_worker), feeds it,
// and judges its CPU time once a render frame.
//
// A script frame may use the CPU left in a window of frames: window_frames times the frame
// budget, less what the frames before it used, and never less than one frame budget. A single
// slow frame is absorbed by the window; a pause of the whole client costs no CPU and so nothing
// at all. A phase over its allowance is interrupted, which stops the script until its file
// changes. If the interrupt does not land, which happens when the script is stuck inside one C
// call, the thread is abandoned once its phase has run `grace_ms` more: the last good list stays
// on screen, disabled, and a fresh thread with a fresh memory block takes over, with the hung
// version of the script stopped. After `max_abandoned` such threads the UI stays on that last
// list for good, as each abandoned thread keeps its block and may keep spinning on an idle core.

typedef struct UiSupervisorConfig {
    ScriptWorkerConfig worker;   // every thread starts from it
    double load_budget_ms;
    double grace_ms;
    int max_abandoned;
    int stop_wait_ms;            // how long shutdown waits for the thread to finish its frame
} UiSupervisorConfig;

typedef struct UiView {
    const DrawList *list;        // never NULL
    bool disabled;               // the list is stale: grey it out and take no clicks
    const char *error;           // the script's error, or ""
    const char *notice;          // what the supervisor did, or ""
} UiView;

typedef struct UiSupervisor UiSupervisor;

// NULL when out of memory.
UiSupervisor *ui_supervisor_start(const UiSupervisorConfig *config);
void ui_supervisor_stop(UiSupervisor *sup);

// Judges the script thread, then hands it this frame's view model. A script whose UI is hidden is
// simply not given frames: it then costs nothing.
void ui_supervisor_frame(UiSupervisor *sup, const ViewModel *vm);
// What to draw this frame.
UiView ui_supervisor_view(UiSupervisor *sup);
void ui_supervisor_event(UiSupervisor *sup, const UiEvent *event);
// Takes the next intent the script emitted for the client's model; false when there is none.
bool ui_supervisor_intent(UiSupervisor *sup, Intent *intent);

// The render thread's view of the handoff: how old each new list was when first drawn.
void ui_supervisor_print_stats(const UiSupervisor *sup, FILE *out);

#endif
