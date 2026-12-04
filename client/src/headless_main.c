/* The headless client: visits one server and reports. Exits 0 only if the visit went well.
   See options_parse for the command line. */

#include <stdio.h>
#include <stdlib.h>

#include "launch.h"
#include "mork_core.h"
#include "platform.h"
#include "visit.h"

constexpr unsigned PUMP_INTERVAL_MS = 1;

int main(int argc, char **argv)
{
    Options options;
    if (!options_parse(&options, argc, argv, nullptr)) {
        return 2;
    }
    MorkSettings settings = {};
    if (!settings_load(&options, &settings)) {
        return 1;
    }
    Host host;
    if (!host_open(&host, &options, &settings)) {
        return 1;
    }
    Visit visit;
    visit_init(&visit, host.core, options.address, visit_ticks(&options, &settings),
               settings.visit_timeout_ms);
    bool pumped = true;
    while (!visit_done(&visit)) {
        MorkResult result = mork_core_pump(host.core);
        if (result != MorkResult_Ok) {
            fprintf(stderr, "the core refused a pump (result %u)\n", (unsigned)result);
            pumped = false;
            break;
        }
        visit_step(&visit);
        if (options.crash_test && visit.stage == VISIT_LISTEN) {
            /* The signal a failed assert raises, in the middle of a visit, so the server loses a
               session it had; a bad pointer would be caught by the sanitizers first. */
            abort();
        }
        sleep_ms(PUMP_INTERVAL_MS);
    }
    bool ok = pumped && visit.ok;
    host_close(&host);
    return ok ? 0 : 1;
}
