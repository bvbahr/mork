#include "ui_supervisor.h"

#include <stdlib.h>
#include <string.h>

#include "clocks.h"
#include "frame_stats.h"

static const DrawList empty_list;

struct UiSupervisor {
    UiSupervisorConfig config;
    ScriptWorker *worker;        // NULL once the UI is on its fallback for good
    int abandoned;
    const DrawList *shown;       // the latest list, in the worker's mailbox or the fallback
    DrawList fallback;           // the last good list of an abandoned thread
    bool on_fallback;
    char notice[256];
    FrameStats list_age;
};

static void start_worker(UiSupervisor *sup, const ScriptWorkerConfig *config) {
    sup->worker = script_worker_start(config);
    if (!sup->worker) snprintf(sup->notice, sizeof sup->notice, "the %s script thread could not start", config->name);
}

UiSupervisor *ui_supervisor_start(const UiSupervisorConfig *config) {
    UiSupervisor *sup = calloc(1, sizeof *sup);
    if (!sup) return NULL;
    sup->config = *config;
    sup->shown = &empty_list;
    frame_stats_init(&sup->list_age, "list age when drawn", 0);
    start_worker(sup, &config->worker);
    return sup;
}

void ui_supervisor_stop(UiSupervisor *sup) {
    if (sup->worker && !script_worker_stop(sup->worker, sup->config.stop_wait_ms)) {
        fprintf(stderr, "%s: the script thread did not finish its frame; abandoned it\n", sup->config.worker.name);
    }
    free(sup);
}

// --- judging the thread -----------------------------------------------------------------------

static double phase_allowance_ms(const UiSupervisor *sup, const WorkerSample *sample) {
    if (sample->phase == WORKER_LOADING) return sup->config.load_budget_ms;
    const ScriptWorkerConfig *worker = &sup->config.worker;
    double left = worker->window_frames * worker->frame_budget_ms - sample->window_cpu_ms;
    return left > worker->frame_budget_ms ? left : worker->frame_budget_ms;
}

// Keeps what the abandoned thread last drew, since its mailbox goes with it.
static void keep_last_list(UiSupervisor *sup) {
    if (sup->shown != &sup->fallback) {
        memcpy(&sup->fallback, sup->shown, sizeof sup->fallback);
        sup->shown = &sup->fallback;
    }
    sup->on_fallback = true;
}

static void abandon(UiSupervisor *sup, const WorkerSample *sample) {
    const char *name = sup->config.worker.name;
    const char *phase = sample->phase == WORKER_LOADING ? "loading" : "`ui`";
    keep_last_list(sup);
    script_worker_abandon(sup->worker);
    sup->worker = NULL;
    sup->abandoned++;
    fprintf(stderr, "%s: %s ignored its interrupt for %.0f ms of CPU; abandoned its thread (%d of %d)\n", name, phase,
            sample->phase_cpu_ms, sup->abandoned, sup->config.max_abandoned);
    if (sup->abandoned >= sup->config.max_abandoned) {
        snprintf(sup->notice, sizeof sup->notice, "UI scripts are off: %d hung past their interrupt", sup->abandoned);
        return;
    }
    ScriptWorkerConfig config = sup->config.worker;
    config.parked = true;
    config.parked_version = sample->version;
    snprintf(config.parked_why, sizeof config.parked_why,
             "%s hung past its interrupt; its VM was abandoned and %s is stopped until it changes", phase,
             config.script_path);
    snprintf(sup->notice, sizeof sup->notice, "a hung UI script was abandoned (%d of %d)", sup->abandoned,
             sup->config.max_abandoned);
    start_worker(sup, &config);
}

static void judge(UiSupervisor *sup) {
    WorkerSample sample;
    if (!script_worker_sample(sup->worker, &sample) || sample.phase == WORKER_IDLE) return;
    double allowance = phase_allowance_ms(sup, &sample);
    if (sample.phase_cpu_ms <= allowance) return;
    if (!sample.interrupted) {
        script_worker_interrupt(sup->worker, sample.phase_seq);
    } else if (sample.phase_cpu_ms > allowance + sup->config.grace_ms) {
        abandon(sup, &sample);
    }
}

void ui_supervisor_frame(UiSupervisor *sup, const ViewModel *vm) {
    if (!sup->worker) return;
    judge(sup);
    if (sup->worker) script_worker_post(sup->worker, vm);
}

// --- what to draw -----------------------------------------------------------------------------

UiView ui_supervisor_view(UiSupervisor *sup) {
    const char *error = "";
    if (sup->worker) {
        bool fresh;
        const DrawList *list = script_worker_list(sup->worker, &fresh);
        // A thread that has not drawn yet leaves the fallback up.
        if (list->seq != 0) {
            if (fresh) frame_stats_record(&sup->list_age, clock_ns_to_ms(clock_wall_ns() - list->published_ns));
            if (sup->on_fallback) sup->notice[0] = '\0';
            sup->shown = list;
            sup->on_fallback = false;
        }
        error = script_worker_status(sup->worker)->error;
    }
    return (UiView){
        .list = sup->shown,
        .disabled = sup->on_fallback || error[0] != '\0',
        .error = error,
        .notice = sup->notice,
    };
}

void ui_supervisor_event(UiSupervisor *sup, const UiEvent *event) {
    if (sup->worker && !script_worker_event(sup->worker, event)) {
        fprintf(stderr, "%s: the event queue is full; dropped an event\n", sup->config.worker.name);
    }
}

bool ui_supervisor_intent(UiSupervisor *sup, Intent *intent) {
    return sup->worker && script_worker_intent(sup->worker, intent);
}

void ui_supervisor_print_stats(const UiSupervisor *sup, FILE *out) {
    fprintf(out, "%s:\n", sup->config.worker.name);
    frame_stats_print(&sup->list_age, out);
}
