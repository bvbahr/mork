#ifndef MORK_CLIENT_VISIT_H
#define MORK_CLIENT_VISIT_H

#include <stdbool.h>
#include <stdint.h>

#include "mork_core.h"

/* A visit is the whole of what this client does with a server so far: connect, listen to some
   ticks, leave in an orderly way. Both mains drive it; call visit_step after every pump. */

#define VISIT_LOG_LINES 16
#define VISIT_LOG_WIDTH 120

typedef enum {
    VISIT_CONNECT,
    VISIT_JOIN,
    VISIT_LISTEN,
    VISIT_LEAVE,
    VISIT_DONE
} VisitStage;

typedef struct Visit {
    MorkCore *core;
    const char *address;
    uint64_t ticks_wanted;
    uint64_t deadline_ms;
    uint64_t timeout_ms;
    VisitStage stage;
    bool ok;
    int log_count;
    char log[VISIT_LOG_LINES][VISIT_LOG_WIDTH];
} Visit;

/* The visit gives up and fails once `timeout_ms` has passed since it began. */
void visit_init(Visit *visit, MorkCore *core, const char *address, uint64_t ticks_wanted, uint64_t timeout_ms);
void visit_step(Visit *visit);
bool visit_done(const Visit *visit);
/* The text of log line `i` counted from the oldest kept line, or NULL past the end. */
const char *visit_log_line(const Visit *visit, int i);

#endif
