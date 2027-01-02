/* The headless client: visits one server and reports. Exits 0 only if the visit went well.
   See options_parse for the command line. */

#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>

#include "core_digest.h"
#include "crash_log.h"
#include "dig.h"
#include "launch.h"
#include "mork_core.h"
#include "platform.h"
#include "report.h"
#include "visit.h"
#include "walk.h"

constexpr unsigned PUMP_INTERVAL_MS = 1;

/* What the visit's content stage loads with: the host's content folder, and no asset folder, as
   this client draws nothing. */
typedef struct {
    Host *host;
    const Options *options;
} HeadlessHold;

static bool hold_content(void *context, MorkContentIdentity identity, MorkDecline *decline, char *why,
                         size_t why_bytes)
{
    const HeadlessHold *hold = context;
    return host_hold_content(hold->host, hold->options, nullptr, identity, decline, why, why_bytes);
}

int main(int argc, char **argv)
{
    if (!core_agrees()) {
        return 1;
    }
    if (!utf8_arguments(&argc, &argv)) {
        fprintf(stderr, "the arguments are not text\n");
        return 2;
    }
    Options options;
    if (!options_parse(&options, argc, argv, nullptr)) {
        return 2;
    }
    crash_log_install(options.crash_log);
    MorkSettings settings = {};
    if (!settings_load(&options, &settings)) {
        return 1;
    }
    /* It draws nothing, so it loads no actor kinds and its session holds no actors. */
    settings.tuning.actors = 0;
    settings.tuning.remote_actors = 0;
    Host host;
    /* Nobody watches it: stderr has said why. */
    HostFailure failure;
    if (!host_open(&host, &options, &settings, &failure)) {
        return 1;
    }
    if (!host_load_content(&host, &options, nullptr, &failure)) {
        host_close(&host);
        return 1;
    }
    Visit visit;
    /* Nobody watches it to be asked, so it trusts a server new to its player, as `ssh -o
       StrictHostKeyChecking=accept-new` does; a changed key is refused all the same. */
    HeadlessHold hold = { .host = &host, .options = &options };
    visit_init(&visit, host.core, options.address, visit_ticks(&options, &settings), &settings, false, options.settle,
               hold_content, &hold, nullptr);
    /* A player given a walk holds its pitch from the start, and its keys from once the server steps
       it and it stands (walk_script). A player given builds makes them from where it stands, looking
       down at the ground ahead unless given a pitch, which a builder aims along. */
    Walk walk;
    walk_init(&walk, settings.turn_rate, settings.hold_ms);
    Dig dig = {};
    dig_script(&dig, &walk, options.break_every, options.place_every);
    bool builds = options.break_every != 0 || options.place_every != 0;
    if (options.pitch_given || !builds) {
        walk_pitch(&walk, options.pitch_turns);
    }
    walk_pace(&walk, options.pace);
    walk_script(&walk, options.held_keys);
    walk_shuttle(&walk, (float)options.shuttle_m);
    walk_stop_after(&walk, (float)options.stop_after_m);
    if (options.hand_given) {
        walk_hand(&walk, options.hand);
    }
    uint64_t stepped_ns = now_ns();
    bool pumped = true;
    bool walked = true;
    while (!visit_done(&visit)) {
        MorkResult result = mork_core_pump(host.core);
        if (result != MorkResult_Ok) {
            fprintf(stderr, "the core gave an error for a pump (result %u)\n", (unsigned)result);
            pumped = false;
            break;
        }
        CpuScope scope = cpu_scope_begin();
        visit_step(&visit);
        cpu_scope_end(host.core, MorkTiming_Visit, scope);
        uint64_t now = now_ns();
        float dt = (float)(now - stepped_ns) / 1e9f;
        stepped_ns = now;
        if ((options.walks || builds) && visit.stage == VISIT_LISTEN) {
            const MorkView *view = mork_core_view(host.core);
            /* The walk's cost, the core's replay of the player's steps among it, is the actors' script's. */
            CpuScope walking = cpu_scope_begin();
            /* No mouse: the keys held are all that turn a scripted player. */
            bool stepped;
            walk_bar_script(&walk, options.settle && !visit.settled);
            if (builds && view->player.tick != 0 && (!options.settle || visit.settled)) {
                stepped = dig_step(&dig, &walk, host.core, view, host.content, (Turn){}, dt, now_ms());
            } else {
                dig_rest(&dig);
                stepped = walk_step(&walk, host.core, view, host.content, (Turn){}, dt, now_ms());
            }
            cpu_scope_end(host.core, MorkTiming_ActorsScript, walking);
            if (!stepped) {
                walked = false;
                break;
            }
        }
        if (options.crash_test && visit.stage == VISIT_LISTEN) {
            /* The signal a failed assert raises, in the middle of a visit, so the server loses a
               session it had; a bad pointer would be caught by the sanitizers first. */
            abort();
        }
        sleep_ms(PUMP_INTERVAL_MS);
    }
    if (builds) {
        printf("builds: %" PRIu64 " asked of the server\n", dig.asked);
    }
    report_timings(host.core);
    bool ok = pumped && walked && visit.ok;
    if (host_close(&host)) {
        visit_release(&visit);
    }
    return ok ? 0 : 1;
}
