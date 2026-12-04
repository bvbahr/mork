/* The headless client: visits one server and reports. Exits 0 only if the visit went well.
   See options_parse for the command line. */

#include <stdio.h>
#include <stdlib.h>

#include "launch.h"
#include "mork_core.h"
#include "platform.h"
#include "visit.h"

#define PUMP_INTERVAL_MS 1u

int main(int argc, char **argv)
{
    Options options;
    if (!options_parse(&options, argc, argv, NULL)) {
        return 2;
    }
    MorkSettings settings;
    if (!settings_load(&options, &settings)) {
        return 1;
    }
    Host host;
    if (!host_open(&host, &options, &settings)) {
        return 1;
    }
    if (options.crash_test) {
        /* The signal a failed assert raises; a bad pointer would be caught by the sanitizers first. */
        abort();
    }

    Visit visit;
    visit_init(&visit, host.core, options.address, visit_ticks(&options, &settings),
               settings.visit_timeout_ms);
    while (!visit_done(&visit)) {
        mork_core_pump(host.core);
        visit_step(&visit);
        sleep_ms(PUMP_INTERVAL_MS);
    }
    bool ok = visit.ok;
    host_close(&host);
    return ok ? 0 : 1;
}
