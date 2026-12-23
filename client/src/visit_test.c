/* A rejoin over a core that only records what it is told (unit_test.h): a disconnect the core's full queue
   refuses is asked again, and a rejoin that ends short of its new session, by its time running out, a decline or
   a session that cannot be begun, holds no session, seat or block and can be tried again. */

#include <string.h>

#include "platform.h"
#include "report.h"
#include "test_check.h"
#include "unit_test.h"
#include "visit.h"

/* The core the visit talks to: its view, which a test sets, and what it was asked. */
static struct {
    MorkView view;
    /* How many disconnects the full queue refuses before one is taken. */
    int refusals;
    int disconnects;
    int session_ends;
    MorkResult begin;
} core;

const MorkView *mork_core_view(const struct MorkCore *handle)
{
    (void)handle;
    return &core.view;
}

MorkResult mork_core_disconnect(struct MorkCore *handle)
{
    (void)handle;
    core.disconnects++;
    if (core.refusals > 0) {
        core.refusals--;
        return MorkResult_QueueFull;
    }
    if (core.view.state != MorkConnState_Connected && core.view.state != MorkConnState_Connecting) {
        return MorkResult_BadState;
    }
    core.view.state = MorkConnState_Closing;
    return MorkResult_Ok;
}

MorkResult mork_core_session_end(struct MorkCore *handle)
{
    (void)handle;
    core.session_ends++;
    if (core.view.session == MorkSessionState_Open) {
        core.view.session = MorkSessionState_Ending;
    }
    return MorkResult_Ok;
}

MorkResult mork_core_connect(struct MorkCore *handle, const char *address)
{
    (void)handle;
    (void)address;
    core.view.state = MorkConnState_Connecting;
    return MorkResult_Ok;
}

MorkResult mork_core_session_plan(struct MorkCore *handle, const MorkSessionTuning *tuning,
                                  const MorkSessionLimits *limits, MorkSessionPlan *out)
{
    (void)handle;
    (void)tuning;
    (void)limits;
    (void)out;
    return MorkResult_BadState;
}

MorkResult mork_core_join(struct MorkCore *handle)
{
    (void)handle;
    return MorkResult_Ok;
}

MorkResult mork_core_session_begin(struct MorkCore *handle, void *block, size_t len)
{
    (void)handle;
    (void)block;
    (void)len;
    if (core.begin == MorkResult_Ok) {
        core.view.session = MorkSessionState_Open;
    }
    return core.begin;
}

MorkResult mork_core_known_servers(struct MorkCore *handle, char *path, size_t bytes)
{
    (void)handle;
    if (bytes > 0) {
        path[0] = '\0';
    }
    return MorkResult_Ok;
}

MorkResult mork_core_look_from(struct MorkCore *handle, int32_t x, int32_t y, int32_t z)
{
    (void)handle;
    (void)x;
    (void)y;
    (void)z;
    return MorkResult_Ok;
}

MorkResult mork_core_actors_view(struct MorkCore *handle, MorkActorsView *out)
{
    (void)handle;
    (void)out;
    return MorkResult_BadState;
}

MorkResult mork_core_trust(struct MorkCore *handle, uint8_t trusted)
{
    (void)handle;
    (void)trusted;
    return MorkResult_BadState;
}

MorkResult mork_core_forget_server(struct MorkCore *handle, const char *address)
{
    (void)handle;
    (void)address;
    return MorkResult_BadState;
}

MorkResult mork_core_decline_join(struct MorkCore *handle, uint32_t decline)
{
    (void)handle;
    (void)decline;
    return MorkResult_BadState;
}

MorkResult mork_core_decline_join_for_actors(struct MorkCore *handle, uint32_t most)
{
    (void)handle;
    (void)most;
    return MorkResult_BadState;
}

MorkResult mork_core_decline_join_for_view_distance(struct MorkCore *handle)
{
    (void)handle;
    return MorkResult_BadState;
}

void report_mark(const char *name, uint64_t since_ns)
{
    (void)name;
    (void)since_ns;
}

uint64_t report_allowance(void)
{
    return 0;
}

void report_block_frozen(const char *block, uint64_t bytes)
{
    (void)block;
    (void)bytes;
}

void report_actors_frozen(uint32_t slots, uint64_t bytes)
{
    (void)slots;
    (void)bytes;
}

void report_block_freed(uint64_t bytes)
{
    (void)bytes;
}

static void unsaid(const char *line)
{
    (void)line;
}

static const MorkText DECLINE_TEXTS[MORK_DECLINE_TEXTS];
static const MorkSettings SETTINGS = { .visit_timeout_ms = 60000 };

/* A played visit holding a session, about to rejoin, its core connected. */
static void listening(Visit *visit)
{
    memset(&core, 0, sizeof core);
    core.view.state = MorkConnState_Connected;
    core.view.session = MorkSessionState_Open;
    visit_init(visit, nullptr, "127.0.0.1:1", 1, &SETTINGS, false, false, nullptr, nullptr, nullptr);
    visit->decline_texts = DECLINE_TEXTS;
    visit->log.output = unsaid;
    visit->stays = true;
    visit->stage = VISIT_LISTEN;
    visit->joined = true;
    visit->session_bytes = 64;
    visit->session_block = block_alloc(visit->session_bytes, 16);
}

/* The core lets the old session go and the connection closes. */
static void left(void)
{
    core.view.session = MorkSessionState_Absent;
    core.view.state = MorkConnState_Closed;
}

static void check_retried(Visit *visit, const char *what)
{
    if (!check(visit_can_retry(visit), "%s", what)) {
        return;
    }
    visit_retry(visit);
    check(visit->stage == VISIT_CONNECT && visit->rejoining, "and its retry is a rejoin again");
}

static void refused_disconnect(void)
{
    Visit visit;
    listening(&visit);
    core.refusals = 2;
    visit_rejoin(&visit);
    check(visit.stage == VISIT_LEAVE && visit.ok, "a refused disconnect leaves a rejoin under way");
    visit_step(&visit);
    visit_step(&visit);
    check(core.disconnects == 3 && core.view.state == MorkConnState_Closing, "it is asked again until it is taken");
    left();
    visit_step(&visit);
    check(visit.stage == VISIT_CONNECT && visit.rejoining && visit.session_block == nullptr,
          "then the old block is freed and the visit joins again");
    visit_release(&visit);
}

static void refused_to_the_end(void)
{
    Visit visit;
    listening(&visit);
    core.refusals = 3;
    visit_rejoin(&visit);
    visit.deadline_ms = 0;
    visit_step(&visit);
    check(visit.stage == VISIT_DONE && !visit.ok && !visit_can_retry(&visit),
          "a rejoin out of time waits for its old block before a retry");
    core.view.session = MorkSessionState_Absent;
    visit_step(&visit);
    visit_step(&visit);
    check(core.view.state == MorkConnState_Closing, "the seat is still asked back once the visit has failed");
    check_retried(&visit, "a rejoin whose disconnect was never taken in time can be tried again");
    visit_release(&visit);
}

static void leave_timed_out(void)
{
    Visit visit;
    listening(&visit);
    visit_rejoin(&visit);
    core.view.session = MorkSessionState_Absent;
    visit.deadline_ms = 0;
    visit_step(&visit);
    check(visit.stage == VISIT_DONE && !visit.ok && visit.session_block == nullptr,
          "a leave out of time fails the rejoin and frees the block the core let go");
    check_retried(&visit, "a rejoin whose leave ran out of time can be tried again");
    visit_release(&visit);
}

/* Takes a rejoin to the server's answer to the join. */
static void rejoin_to_join(Visit *visit)
{
    listening(visit);
    visit_rejoin(visit);
    left();
    visit_step(visit);
    visit_step(visit);
    check(visit->stage == VISIT_JOIN, "the rejoin asks to join");
    /* As the content stage would have planned it. */
    visit->plan = (MorkSessionPlan){ .footprint = { .bytes = 64, .alignment = 16 } };
}

static void declined(void)
{
    Visit visit;
    rejoin_to_join(&visit);
    core.view.state = MorkConnState_Declined;
    core.view.decline = MorkDecline_ServerFull;
    visit_step(&visit);
    check(visit.stage == VISIT_DONE && !visit.ok, "a declined rejoin fails");
    check_retried(&visit, "a declined rejoin can be tried again");
    visit_release(&visit);
}

static void session_not_begun(void)
{
    Visit visit;
    rejoin_to_join(&visit);
    core.view.state = MorkConnState_Connected;
    core.begin = MorkResult_BadState;
    visit_step(&visit);
    check(visit.stage == VISIT_DONE && !visit.ok && core.view.state == MorkConnState_Closing,
          "a rejoin whose session cannot begin fails and gives its seat back");
    check_retried(&visit, "a rejoin whose session cannot begin can be tried again");
    visit_release(&visit);
}

static void session_begun(void)
{
    Visit visit;
    rejoin_to_join(&visit);
    core.view.state = MorkConnState_Connected;
    visit_step(&visit);
    check(visit.stage == VISIT_LISTEN && !visit.rejoining && visit.joined, "a rejoin ends as its session opens");
    visit_release(&visit);
}

void visit_checks(void)
{
    refused_disconnect();
    refused_to_the_end();
    leave_timed_out();
    declined();
    session_not_begun();
    session_begun();
}
