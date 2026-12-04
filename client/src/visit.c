#include "visit.h"

#include <inttypes.h>
#include <stdarg.h>
#include <stdio.h>
#include <string.h>

#include "platform.h"

static void visit_log(Visit *visit, const char *format, ...)
{
    char *line = visit->log[visit->log_count % VISIT_LOG_LINES];
    va_list args;
    va_start(args, format);
    vsnprintf(line, VISIT_LOG_WIDTH, format, args);
    va_end(args);
    visit->log_count++;
    printf("%s\n", line);
    fflush(stdout);
}

void visit_init(Visit *visit, MorkCore *core, const char *address, uint64_t ticks_wanted, uint64_t timeout_ms)
{
    memset(visit, 0, sizeof *visit);
    visit->core = core;
    visit->address = address;
    visit->ticks_wanted = ticks_wanted;
    visit->timeout_ms = timeout_ms;
    visit->deadline_ms = now_ms() + timeout_ms;
    visit->stage = VISIT_CONNECT;
    visit->ok = true;
}

bool visit_done(const Visit *visit)
{
    return visit->stage == VISIT_DONE;
}

const char *visit_log_line(const Visit *visit, int i)
{
    int kept = visit->log_count < VISIT_LOG_LINES ? visit->log_count : VISIT_LOG_LINES;
    if (i < 0 || i >= kept) {
        return nullptr;
    }
    return visit->log[(visit->log_count - kept + i) % VISIT_LOG_LINES];
}

static void fail(Visit *visit, const char *reason)
{
    visit_log(visit, "FAIL: %s", reason);
    visit->ok = false;
    visit->stage = VISIT_DONE;
}

static void finish(Visit *visit, const MorkView *view)
{
    visit_log(visit, "link: sent %" PRIu64 " datagrams %" PRIu64 " bytes, received %" PRIu64 " datagrams %" PRIu64
                     " bytes, dropped %" PRIu64,
              view->link.datagrams_sent, view->link.bytes_sent, view->link.datagrams_received,
              view->link.bytes_received, view->link.datagrams_dropped);
    visit_log(visit, "visit-result OK");
    visit->stage = VISIT_DONE;
}

void visit_step(Visit *visit)
{
    const MorkView *view = mork_core_view(visit->core);
    if (view == nullptr) {
        if (visit->stage != VISIT_DONE) {
            fail(visit, "the core refused the view");
        }
        return;
    }
    if (visit->stage != VISIT_DONE && now_ms() > visit->deadline_ms) {
        fail(visit, "timed out");
        return;
    }
    switch (visit->stage) {
    case VISIT_CONNECT:
        if (mork_core_connect(visit->core, visit->address) != MorkResult_Ok) {
            fail(visit, "connect refused");
            return;
        }
        visit_log(visit, "connecting to %s", visit->address);
        visit->stage = VISIT_JOIN;
        break;
    case VISIT_JOIN:
        if (view->state == MorkConnState_Connected) {
            visit_log(visit, "joined: server ticks %" PRIu32 " times a second", view->server_tick_hz);
            visit->stage = VISIT_LISTEN;
        } else if (view->state == MorkConnState_Failed) {
            fail(visit, "could not join");
        }
        break;
    case VISIT_LISTEN:
        if (view->state == MorkConnState_Failed) {
            fail(visit, "the connection failed");
        } else if (view->state == MorkConnState_Closed) {
            fail(visit, "the server ended the session early");
        } else if (view->ticks_received >= visit->ticks_wanted) {
            visit_log(visit, "heard %" PRIu64 " ticks, up to server tick %" PRIu64, view->ticks_received,
                      view->last_server_tick);
            if (mork_core_disconnect(visit->core) != MorkResult_Ok) {
                fail(visit, "could not leave");
                return;
            }
            visit->stage = VISIT_LEAVE;
        }
        break;
    case VISIT_LEAVE:
        if (view->state == MorkConnState_Closed) {
            finish(visit, view);
        } else if (view->state == MorkConnState_Failed) {
            fail(visit, "the connection failed while leaving");
        }
        break;
    case VISIT_DONE:
        break;
    }
}
