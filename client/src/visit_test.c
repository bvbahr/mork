/* A rejoin over a core that only records what it is told (unit_test.h): a disconnect the core's full queue
   refuses is asked again, and a rejoin that ends short of its new session, by its time running out, a decline or
   a session that cannot be begun, holds no session, seat or block and can be tried again. */

#include <stdio.h>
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
    /* The limits of the last plan asked for. */
    MorkSessionLimits planned;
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
    core.planned = *limits;
    *out = (MorkSessionPlan){ .footprint = { .bytes = 64, .alignment = 16 }, .actor_slots = 5 };
    return MorkResult_Ok;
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

/* What the budget leaves, as the made-up ledger says. */
static constexpr uint64_t LEFT_BYTES = 500;

uint64_t report_allowance(void)
{
    return LEFT_BYTES;
}

/* What the client that draws was asked for and froze, in order. */
static struct {
    char said[64];
    uint32_t slots;
    bool refuses;
} drawn;

static void say(const char *what)
{
    size_t at = strlen(drawn.said);
    snprintf(drawn.said + at, sizeof drawn.said - at, "%s", what);
}

static uint64_t frozen_bytes;

uint64_t unit_test_frozen_bytes(void)
{
    return frozen_bytes;
}

void report_block_frozen(const char *block, uint64_t bytes)
{
    frozen_bytes += bytes;
    say(block);
    say(";");
}

void report_actors_frozen(uint32_t slots, uint64_t bytes)
{
    (void)slots;
    (void)bytes;
}

void report_block_freed(uint64_t bytes)
{
    frozen_bytes -= bytes;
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

static bool drawn_bytes(void *context, MorkSessionLimits *limits, uint64_t *held)
{
    (void)context;
    say("count;");
    *held = 300;
    limits->client_bytes_per_actor = 7;
    limits->client_bytes_of_kinds = 1000;
    return true;
}

static bool drawn_hold(void *context, uint32_t slots)
{
    (void)context;
    say("actors;");
    drawn.slots = slots;
    return !drawn.refuses;
}

/* A plan is told what the client holds for its actors and that what it holds of them now is free to it, and the
   session opens once they are held, so that the footprints it is frozen at count them; a session whose actors cannot
   be held is given up. */
static void actors_are_counted_and_held_before_the_session(void)
{
    for (int refuses = 0; refuses <= 1; refuses++) {
        memset(&drawn, 0, sizeof drawn);
        drawn.refuses = refuses != 0;
        Visit visit;
        rejoin_to_join(&visit);
        visit.drawing = (VisitDrawing){ .actor_bytes = drawn_bytes, .actors = drawn_hold };
        visit.planned = false;
        core.view.state = MorkConnState_AwaitingContent;
        core.view.held_content_matches = 1;
        visit_step(&visit);
        check(core.planned.client_bytes_per_actor == 7 && core.planned.client_bytes_of_kinds == 1000,
              "the plan is not told the actors' bytes");
        check(core.planned.allowance_bytes == LEFT_BYTES + 300, "the plan is allowed %llu bytes",
              (unsigned long long)core.planned.allowance_bytes);
        drawn.said[0] = '\0';
        core.view.state = MorkConnState_Connected;
        visit_step(&visit);
        check(drawn.slots == 5, "the actors held are not for the plan's %u slots", (unsigned)drawn.slots);
        if (refuses) {
            check(visit.stage == VISIT_DONE && !visit.ok && visit.session_block == nullptr
                      && strcmp(drawn.said, "actors;") == 0,
                  "a session whose actors cannot be held is opened: %s", drawn.said);
        } else {
            check(strcmp(drawn.said, "actors;session;") == 0, "the actors are not held before the session: %s",
                  drawn.said);
        }
        visit_release(&visit);
    }
}

void visit_checks(void)
{
    actors_are_counted_and_held_before_the_session();
    refused_disconnect();
    refused_to_the_end();
    leave_timed_out();
    declined();
    session_not_begun();
    session_begun();
}
