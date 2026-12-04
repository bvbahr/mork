#ifndef MORK_CLIENT_FLOW_H
#define MORK_CLIENT_FLOW_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "mork_core.h"

/* Drives the core through the spike's session flow, one server after another:
   connect, size and provide the session block from the announced capacities, freeze, check the
   digest stream, idle, disconnect. Call flow_step after every pump. */

#define FLOW_LOG_LINES 24
#define FLOW_LOG_WIDTH 120

typedef enum {
    FLOW_CONNECT,
    FLOW_HANDSHAKE,
    FLOW_STREAM,
    FLOW_SETTLE,
    FLOW_CLOSE,
    FLOW_DONE
} FlowStage;

typedef struct Flow {
    MorkCore *core;
    const char *const *servers;
    int server_count;
    int server_index;
    FlowStage stage;

    void *session_block;
    size_t session_bytes;
    size_t previous_session_bytes;
    bool capacities_differ;

    MorkAllocReport at_connect;
    MorkAllocReport at_freeze;
    MorkAllocReport at_stream_end;
    uint64_t freeze_pump;
    uint64_t stream_end_pump;
    uint64_t settle_end_pump;

    bool ok;
    int log_count;
    char log[FLOW_LOG_LINES][FLOW_LOG_WIDTH];
} Flow;

void flow_init(Flow *flow, MorkCore *core, const char *const *servers, int server_count);
void flow_step(Flow *flow);
bool flow_done(const Flow *flow);
/* The text of log line `i` counted from the oldest kept line, or NULL past the end. */
const char *flow_log_line(const Flow *flow, int i);

#endif
