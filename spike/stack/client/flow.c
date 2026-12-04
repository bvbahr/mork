#include "flow.h"

#include <inttypes.h>
#include <stdarg.h>
#include <stdio.h>
#include <string.h>

#include "platform.h"

/* Pumps the flow idles through after the digest stream ends, to measure steady state. */
#define SETTLE_PUMPS 100

static const char *const phase_names[] = { "process", "handshake", "session", "frozen" };

static MorkAllocReport alloc_report(void);

static void flow_log(Flow *flow, const char *format, ...)
{
    char *line = flow->log[flow->log_count % FLOW_LOG_LINES];
    va_list args;
    va_start(args, format);
    vsnprintf(line, FLOW_LOG_WIDTH, format, args);
    va_end(args);
    flow->log_count++;
    printf("%s\n", line);
}

void flow_init(Flow *flow, MorkCore *core, const char *const *servers, int server_count)
{
    memset(flow, 0, sizeof *flow);
    flow->core = core;
    flow->servers = servers;
    flow->server_count = server_count;
    flow->stage = FLOW_CONNECT;
    flow->ok = true;

    MorkAllocReport init = alloc_report();
    flow_log(flow, "init: core %" PRIu64 " allocs (%" PRIu64 " bytes), runtime %" PRIu64 " allocs (%" PRIu64
                   " bytes)",
             init.core[MorkPhase_Process].allocs, init.core[MorkPhase_Process].bytes,
             init.runtime[MorkPhase_Process].allocs, init.runtime[MorkPhase_Process].bytes);
}

bool flow_done(const Flow *flow)
{
    return flow->stage == FLOW_DONE;
}

const char *flow_log_line(const Flow *flow, int i)
{
    int kept = flow->log_count < FLOW_LOG_LINES ? flow->log_count : FLOW_LOG_LINES;
    if (i < 0 || i >= kept) {
        return NULL;
    }
    return flow->log[(flow->log_count - kept + i) % FLOW_LOG_LINES];
}

static void fail(Flow *flow, const char *reason)
{
    flow_log(flow, "FAIL: %s", reason);
    flow->ok = false;
    if (flow->session_block != NULL) {
        /* Once disconnect returns, or the connection has ended, the block is ours again. */
        mork_core_disconnect(flow->core);
        block_free(flow->session_block);
        flow->session_block = NULL;
    }
    flow->stage = FLOW_DONE;
}

static MorkAllocReport alloc_report(void)
{
    MorkAllocReport report;
    mork_core_alloc_report(&report);
    return report;
}

static MorkAllocCounters minus(MorkAllocCounters now, MorkAllocCounters then)
{
    return (MorkAllocCounters){ now.allocs - then.allocs, now.bytes - then.bytes };
}

static double per_pump(uint64_t count, uint64_t pumps)
{
    return pumps == 0 ? 0.0 : (double)count / (double)pumps;
}

/* The per-phase table and the steady-state split, for the session that just ended. */
static void print_allocations(const Flow *flow, const MorkAllocReport *end)
{
    printf("  phase       core allocs      core bytes   runtime allocs   runtime bytes\n");
    for (int phase = 0; phase < 4; phase++) {
        MorkAllocCounters core = minus(end->core[phase], flow->at_connect.core[phase]);
        MorkAllocCounters runtime = minus(end->runtime[phase], flow->at_connect.runtime[phase]);
        printf("  %-10s %12" PRIu64 " %15" PRIu64 " %16" PRIu64 " %15" PRIu64 "\n", phase_names[phase],
               core.allocs, core.bytes, runtime.allocs, runtime.bytes);
    }
    const int frozen = MorkPhase_Frozen;
    uint64_t pumps = flow->settle_end_pump - flow->freeze_pump;
    uint64_t idle_pumps = flow->settle_end_pump - flow->stream_end_pump;
    MorkAllocCounters core = minus(end->core[frozen], flow->at_freeze.core[frozen]);
    MorkAllocCounters runtime = minus(end->runtime[frozen], flow->at_freeze.runtime[frozen]);
    MorkAllocCounters idle = minus(end->runtime[frozen], flow->at_stream_end.runtime[frozen]);
    printf("  frozen, %" PRIu64 " pumps: core %" PRIu64 " allocs (%.3f/pump), runtime %" PRIu64
           " allocs (%.3f/pump)\n",
           pumps, core.allocs, per_pump(core.allocs, pumps), runtime.allocs, per_pump(runtime.allocs, pumps));
    printf("  frozen and idle, %" PRIu64 " pumps: runtime %" PRIu64 " allocs (%.3f/pump)\n", idle_pumps,
           idle.allocs, per_pump(idle.allocs, idle_pumps));
}

/* Checks the finished session and prints its summary. */
static void finish_session(Flow *flow, const MorkView *view, const MorkAllocReport *end)
{
    MorkAllocCounters frozen_core = minus(end->core[MorkPhase_Frozen], flow->at_freeze.core[MorkPhase_Frozen]);
    flow_log(flow, "session %d %s: %u/%u digests match, block %zu bytes, frozen core allocs %" PRIu64,
             flow->server_index + 1, flow->servers[flow->server_index], view->digests_matched,
             view->digests_checked, flow->session_bytes, frozen_core.allocs);
    print_allocations(flow, end);
    if (view->digests_checked == 0 || view->digests_matched != view->digests_checked) {
        fail(flow, "digest mismatch or empty stream");
    } else if (frozen_core.allocs != 0) {
        fail(flow, "core-owned code allocated after freeze");
    }
}

static void begin_connect(Flow *flow)
{
    if (flow->server_index >= flow->server_count) {
        if (flow->server_count > 1 && !flow->capacities_differ) {
            fail(flow, "rejoin did not size a different session block");
            return;
        }
        flow_log(flow, "flow-result %s", flow->ok ? "OK" : "FAIL");
        flow->stage = FLOW_DONE;
        return;
    }
    flow->at_connect = alloc_report();
    if (mork_core_connect(flow->core, flow->servers[flow->server_index]) != MorkResult_Ok) {
        fail(flow, "connect refused");
        return;
    }
    flow->stage = FLOW_HANDSHAKE;
}

static void provide_session(Flow *flow, const MorkView *view)
{
    MorkFootprint footprint = mork_core_session_footprint(flow->core);
    flow->session_bytes = footprint.bytes;
    flow->session_block = block_alloc(footprint.bytes, footprint.alignment);
    if (flow->session_block == NULL
        || mork_core_session_begin(flow->core, flow->session_block, footprint.bytes) != MorkResult_Ok) {
        fail(flow, "session block refused");
        return;
    }
    if (flow->server_index > 0 && footprint.bytes != flow->previous_session_bytes) {
        flow->capacities_differ = true;
    }
    flow->previous_session_bytes = footprint.bytes;
    flow_log(flow, "announced chunk_slots %u actor_slots %u: session block %zu bytes",
             view->announced_chunk_slots, view->announced_actor_slots, footprint.bytes);

    flow->at_freeze = alloc_report();
    flow->freeze_pump = view->pumps;
    if (mork_core_freeze(flow->core) != MorkResult_Ok) {
        fail(flow, "freeze refused");
        return;
    }
    flow->stage = FLOW_STREAM;
}

void flow_step(Flow *flow)
{
    const MorkView *view = mork_core_view(flow->core);
    switch (flow->stage) {
    case FLOW_CONNECT:
        begin_connect(flow);
        break;
    case FLOW_HANDSHAKE:
        if (view->state == MorkConnState_AwaitingSession) {
            provide_session(flow, view);
        } else if (view->state == MorkConnState_Refused || view->state == MorkConnState_Failed) {
            fail(flow, "handshake ended badly");
        }
        break;
    case FLOW_STREAM:
        if (view->state == MorkConnState_Failed) {
            fail(flow, "connection failed while streaming");
        } else if (view->stream_ended != 0) {
            flow->at_stream_end = alloc_report();
            flow->stream_end_pump = view->pumps;
            flow->stage = FLOW_SETTLE;
        }
        break;
    case FLOW_SETTLE:
        if (view->pumps - flow->stream_end_pump >= SETTLE_PUMPS) {
            MorkAllocReport end = alloc_report();
            flow->settle_end_pump = view->pumps;
            finish_session(flow, view, &end);
            if (flow->stage == FLOW_DONE) {
                break;
            }
            mork_core_disconnect(flow->core);
            flow->stage = FLOW_CLOSE;
        }
        break;
    case FLOW_CLOSE:
        if (view->state == MorkConnState_Closed) {
            block_free(flow->session_block);
            flow->session_block = NULL;
            flow->server_index++;
            flow->stage = FLOW_CONNECT;
        }
        break;
    case FLOW_DONE:
        break;
    }
}
