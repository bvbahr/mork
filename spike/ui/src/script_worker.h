#ifndef SCRIPT_WORKER_H
#define SCRIPT_WORKER_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <time.h>

#include "draw_list.h"
#include "intent.h"
#include "ui_event.h"
#include "view_model.h"

// A thread that runs one UI script's Janet VM (janet_host) in a memory block of its own, and
// talks to the render thread only through lock-free mailboxes:
// - in: the latest view model, and the player's events by node id;
// - out: the latest finished draw list, the intents the client's model knows, and the script's
//   error. Every intent is also printed to stdout, one per line.
// Each view model the render thread posts wakes it for one script frame: reload the script if its
// file changed, emit the intents of the events queued so far, call `ui`, build the list, collect.
//
// For its supervisor it shows which phase it is in (loading, frame or idle), the CPU time the
// phase has used, and that of the frames before it; the supervisor may interrupt a phase, and
// may abandon a thread whose interrupt does not land. An abandoned thread is never touched
// again: it keeps running at idle priority until its script returns, if ever, then frees its
// block and itself. It emits no intent after it is abandoned.

typedef enum { WORKER_IDLE, WORKER_LOADING, WORKER_FRAME } WorkerPhase;

enum { SCRIPT_WORKER_MAX_WINDOW = 64 };

typedef struct ScriptWorkerConfig {
    const char *name;            // for messages and stats
    const char *script_path;
    size_t block_size;
    size_t soft_limit;
    size_t max_source_bytes;
    int window_frames;           // frames, the current one included, whose CPU times are summed
    double frame_budget_ms;      // a frame's CPU budget, over which stats count it a stall
    // Starts with this version of the script stopped, for the reason given.
    bool parked;
    struct timespec parked_version;
    char parked_why[512];
    bool stats;                  // print the thread's timings when it stops
} ScriptWorkerConfig;

typedef struct WorkerSample {
    WorkerPhase phase;
    uint64_t phase_seq;          // tells one phase from the next
    double phase_cpu_ms;         // CPU the current phase has used so far
    double window_cpu_ms;        // CPU of the window_frames - 1 frames before the current one
    bool interrupted;            // the current phase was interrupted
    struct timespec version;     // the script version last loaded, or being loaded
} WorkerSample;

typedef struct ScriptStatus {
    char error[512];             // empty while the script runs well
} ScriptStatus;

typedef struct ScriptWorker ScriptWorker;

// NULL when the thread or its memory cannot be had.
ScriptWorker *script_worker_start(const ScriptWorkerConfig *config);

// --- for the render thread; none of these wait on the script thread ---

// Hands over the view model for the next script frame and wakes the thread for it.
void script_worker_post(ScriptWorker *worker, const ViewModel *vm);
// Queues an event on the last list; false when the queue is full.
bool script_worker_event(ScriptWorker *worker, const UiEvent *event);
// Takes the next intent the script emitted; false when there is none.
bool script_worker_intent(ScriptWorker *worker, Intent *intent);
// The latest list, which stays valid until the next call; seq 0 before the first.
const DrawList *script_worker_list(ScriptWorker *worker, bool *fresh);
const ScriptStatus *script_worker_status(ScriptWorker *worker);

// --- for the supervisor ---

// False when the thread is switching phases right now; sample again next frame.
bool script_worker_sample(ScriptWorker *worker, WorkerSample *sample);
// Interrupts phase `phase_seq` if it is still running and not yet interrupted.
void script_worker_interrupt(ScriptWorker *worker, uint64_t phase_seq);
// Asks the thread to finish its frame and stop, and waits up to `wait_ms` for it. True when it
// stopped and is freed; false when it did not and was abandoned instead.
bool script_worker_stop(ScriptWorker *worker, int wait_ms);
// Lets go of the thread for good; it frees itself if it ever ends.
void script_worker_abandon(ScriptWorker *worker);

#endif
