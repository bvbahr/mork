/* A visit over a core that only records what it is told (unit_test.h). A rejoin whose disconnect the core's full
   queue refuses is asked again, and one that ends short of its new session, by its time running out, a decline or
   a session that cannot be begun, holds no session, seat or block and can be tried again. A visit that meets a
   replacement, whenever it does, is told as replaced and cannot be tried again; one the server closes on while it
   joins fails at once. A visit for play loads for as long as chunks arrive and gives up once none does; a scripted
   one's wait is bounded whatever arrives. A visit that sees from its player's eyes looks from nowhere until the
   player is placed. */

#include <stdio.h>
#include <string.h>

#include "platform.h"
#include "report.h"
#include "test_check.h"
#include "ui_view_model.h"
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
    /* How often the core was told where the client looks from, and where it was told last. */
    int looks;
    int32_t looked_from[3];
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
    core.looks++;
    core.looked_from[0] = x;
    core.looked_from[1] = y;
    core.looked_from[2] = z;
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
/* The longest limit the settings hold, 49 days. A test brings a deadline nearer and never waits, so what is left of
   a wait is real time: at least a sixth of this wherever a check needs a visit still waiting, days that no run's
   steps take, on any host. */
static constexpr uint32_t LIMIT_MS = UINT32_MAX;
static const MorkSettings SETTINGS = { .visit_timeout_ms = LIMIT_MS, .visit_centre = { 0, 1, 0 } };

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

/* A first join at the server's answer, its plan made and no session yet. */
static void joining(Visit *visit)
{
    listening(visit);
    visit->joined = false;
    visit_release(visit);
    core.view.session = MorkSessionState_Absent;
    visit->stage = VISIT_JOIN;
    visit->plan = (MorkSessionPlan){ .footprint = { .bytes = 64, .alignment = 16 } };
}

/* The screen a done visit is shown, and its offer to try again, which the client asks before it retries. */
static void check_replaced(const Visit *visit, const char *when)
{
    bool retry = visit_can_retry(visit);
    UiStage shown = visit->stage == VISIT_DONE ? ui_stage_of_ended_visit(visit, retry, false) : UI_STAGE_CONNECTING;
    check(shown == UI_STAGE_REPLACED, "replaced %s is shown as %s", when, UI_STAGE_NAMES[shown]);
    check(!retry, "replaced %s offers a retry", when);
}

/* The core can apply the welcome and the replacement before one step, so the first view after the welcome may
   already say replaced; it is told so even when the same long frame ran the limit out. */
static void replaced_at_the_join(void)
{
    for (int out_of_time = 0; out_of_time <= 1; out_of_time++) {
        Visit visit;
        joining(&visit);
        core.view.state = MorkConnState_Replaced;
        if (out_of_time != 0) {
            visit.deadline_ms = 0;
        }
        visit_step(&visit);
        check_replaced(&visit, out_of_time != 0 ? "at a join out of time" : "at the join");
        visit_release(&visit);
    }
}

static void replaced_at_a_rejoin(void)
{
    Visit visit;
    rejoin_to_join(&visit);
    core.view.state = MorkConnState_Replaced;
    visit_step(&visit);
    check_replaced(&visit, "while a rejoin joins");
    visit_release(&visit);

    listening(&visit);
    visit_rejoin(&visit);
    core.view.session = MorkSessionState_Absent;
    core.view.state = MorkConnState_Replaced;
    visit_step(&visit);
    check_replaced(&visit, "while a rejoin leaves");
    visit_release(&visit);
}

static void replaced_after_the_session_opens(void)
{
    Visit visit;
    joining(&visit);
    core.view.state = MorkConnState_Connected;
    visit_step(&visit);
    check(visit.stage == VISIT_LISTEN, "the visit joins");
    core.view.state = MorkConnState_Replaced;
    visit_step(&visit);
    check_replaced(&visit, "a step after the session opens");
    visit_release(&visit);
}

/* A join that timed out may be welcomed and replaced afterwards: its retry is told so and takes nothing back. */
static void replaced_after_a_join_timed_out(void)
{
    Visit visit;
    joining(&visit);
    core.view.state = MorkConnState_Connecting;
    visit.deadline_ms = 0;
    visit_step(&visit);
    if (!check(visit_can_retry(&visit), "a join out of time can be tried again")) {
        return;
    }
    core.view.state = MorkConnState_Replaced;
    visit_retry(&visit);
    visit_step(&visit);
    check(core.view.state == MorkConnState_Replaced, "a retry connects again over a replacement");
    check_replaced(&visit, "before a retry");
    visit_release(&visit);
}

static void closed_while_joining(void)
{
    Visit visit;
    joining(&visit);
    core.view.state = MorkConnState_Closed;
    visit_step(&visit);
    check(visit.stage == VISIT_DONE && !visit.ok && visit_can_retry(&visit)
              && ui_stage_of_ended_visit(&visit, true, false) == UI_STAGE_FAILED,
          "a join the server closes on fails at once and can be tried again");
    visit_release(&visit);

    /* A close is what a leave waits for. */
    listening(&visit);
    visit.stage = VISIT_LEAVE;
    left();
    visit_step(&visit);
    check(visit.stage == VISIT_DONE && visit.ok, "a leave ends as the server closes");
    visit_release(&visit);
}

/* The wait of a joined visit for its view: the limit and the time of its one tick at the rate the test's server
   says. */
static constexpr uint32_t TICK_HZ = 20;
static constexpr uint64_t WHOLE_WAIT_MS = (uint64_t)LIMIT_MS + 1000 / TICK_HZ;

/* Lets `ms` of the visit's wait go by, by bringing its deadline that much nearer, as no test waits on the clock:
   the whole wait and a millisecond more puts any deadline set up to now in the past. It stops at 0, as the clock
   may have started more recently than `ms` ago, and 0 is as surely past. */
static void go_by(Visit *visit, uint64_t ms)
{
    visit->deadline_ms -= ms < visit->deadline_ms ? ms : visit->deadline_ms;
}

/* A visit that has just joined, after most of the limit went on the join, its session open and no chunk held. */
static void loading(Visit *visit, bool for_play)
{
    joining(visit);
    visit->for_play = for_play;
    core.view.server_tick_hz = TICK_HZ;
    go_by(visit, WHOLE_WAIT_MS * 2 / 3);
    visit_step(visit);
    check(visit->stage == VISIT_LISTEN && visit->ok, "the visit joins");
}

/* Steps the visit with `held` chunks held, `taken` taken in since its session began and its server ticked on. */
static void step_holding(Visit *visit, uint32_t held, uint64_t taken)
{
    core.view.world.chunks_resident = held;
    core.view.world.chunks_taken_in = taken;
    core.view.ticks_received += TICK_HZ;
    visit_step(visit);
}

static void play_loads_while_chunks_arrive(void)
{
    Visit visit;
    loading(&visit, true);
    go_by(&visit, WHOLE_WAIT_MS * 2 / 3);
    visit_step(&visit);
    check(visit.stage == VISIT_LISTEN, "a visit for play waits on its view from the join");
    step_holding(&visit, 100, 100);
    /* A player who walks while the view loads lets chunks go as others come. */
    static const uint32_t HELD[] = { 101, 101, 40 };
    for (int i = 0; i < 3; i++) {
        go_by(&visit, WHOLE_WAIT_MS + 1);
        step_holding(&visit, HELD[i], 101 + (uint64_t)i);
        check(visit.stage == VISIT_LISTEN && visit.ok, "a chunk taken in restarts the wait, with %u held",
              (unsigned)HELD[i]);
    }
    visit_release(&visit);
}

static void play_gives_up_on_a_silent_server(void)
{
    /* Held fewer, as many and more: with none taken in, none is progress. */
    for (uint32_t held = 99; held <= 101; held++) {
        Visit visit;
        loading(&visit, true);
        step_holding(&visit, 100, 100);
        go_by(&visit, WHOLE_WAIT_MS + 1);
        step_holding(&visit, held, 100);
        check(visit.stage == VISIT_DONE && !visit.ok,
              "a visit for play goes on with %u chunks held after 100, none taken in, and only ticks",
              (unsigned)held);
        visit_release(&visit);
    }
}

/* A rejoin's session counts from 0: its first chunk is progress though the last session took in more, and that
   session's count is none. */
static void a_rejoin_counts_its_own_chunks(void)
{
    for (uint64_t taken = 0; taken <= 1; taken++) {
        Visit visit;
        loading(&visit, true);
        step_holding(&visit, 100, 100);
        visit_rejoin(&visit);
        left();
        visit_step(&visit);
        visit_step(&visit);
        visit.plan = (MorkSessionPlan){ .footprint = { .bytes = 64, .alignment = 16 } };
        core.view.state = MorkConnState_Connected;
        visit_step(&visit);
        check(visit.stage == VISIT_LISTEN && visit.ok, "the visit rejoins");
        go_by(&visit, WHOLE_WAIT_MS + 1);
        step_holding(&visit, (uint32_t)taken, taken);
        check((visit.stage == VISIT_LISTEN) == (taken != 0), "a rejoin with %u chunks taken in %s", (unsigned)taken,
              taken != 0 ? "gives up" : "goes on");
        visit_release(&visit);
    }
}

static void a_scripted_wait_is_bounded(void)
{
    Visit visit;
    loading(&visit, false);
    go_by(&visit, WHOLE_WAIT_MS / 6);
    step_holding(&visit, 100, 100);
    check(visit.stage == VISIT_LISTEN, "a scripted visit within its limit goes on");
    go_by(&visit, WHOLE_WAIT_MS);
    step_holding(&visit, 200, 200);
    check(visit.stage == VISIT_DONE && !visit.ok, "a scripted visit past its limit goes on as chunks arrive");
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

/* A join whose session has just opened, seen from the player's eyes or not, the player not yet told of. */
static void opened(Visit *visit, bool from_eyes)
{
    joining(visit);
    visit->from_eyes = from_eyes;
    core.view.state = MorkConnState_Connected;
    visit_step(visit);
    check(visit->stage == VISIT_LISTEN, "the visit joins");
}

/* Whether the core was told `looks` times where the client looks from, last `chunk`. */
static void check_looked(int looks, const int32_t chunk[3], const char *when)
{
    check(core.looks == looks && memcmp(core.looked_from, chunk, sizeof core.looked_from) == 0,
          "%s: %d looks, the last from %d %d %d", when, core.looks, (int)core.looked_from[0], (int)core.looked_from[1],
          (int)core.looked_from[2]);
}

/* Until the player is placed a window's camera holds a viewpoint, far from where the player may stand. */
static const int32_t VIEWPOINT_CHUNK[3] = { 7, 2, -4 };
static const int32_t EYE_CHUNK[3] = { -22, 1, 11 };

static void a_visit_that_sees_from_its_player_looks_only_once_it_is_placed(void)
{
    Visit visit;
    opened(&visit, true);
    visit_look_from(&visit, VIEWPOINT_CHUNK);
    visit_step(&visit);
    check(core.looks == 0, "%d looks before the player is placed", core.looks);
    core.view.player.tick = 1;
    visit_look_from(&visit, EYE_CHUNK);
    check_looked(1, EYE_CHUNK, "once placed");
    visit_look_from(&visit, EYE_CHUNK);
    check_looked(1, EYE_CHUNK, "standing still");
    visit_release(&visit);
}

/* The rejoined session's player is placed anew, while the camera still holds the eye the player left from: the same
   chunk the visit looked from last, which the new session has not been told. */
static void a_rejoined_visit_looks_only_once_the_player_is_placed_again(void)
{
    Visit visit;
    opened(&visit, true);
    core.view.player.tick = 1;
    visit_look_from(&visit, EYE_CHUNK);
    visit_rejoin(&visit);
    left();
    visit_step(&visit);
    visit_step(&visit);
    visit.plan = (MorkSessionPlan){ .footprint = { .bytes = 64, .alignment = 16 } };
    /* The core forgets the player as the new connection is made. */
    core.view.player.tick = 0;
    core.view.state = MorkConnState_Connected;
    visit_step(&visit);
    check(visit.stage == VISIT_LISTEN, "the visit rejoins");
    visit_look_from(&visit, EYE_CHUNK);
    check(core.looks == 1, "%d looks before the rejoined player is placed", core.looks);
    core.view.player.tick = 1;
    visit_look_from(&visit, EYE_CHUNK);
    check_looked(2, EYE_CHUNK, "once placed again");
    visit_release(&visit);
}

static void a_player_placed_in_the_configured_centre_still_looks(void)
{
    Visit visit;
    opened(&visit, true);
    core.view.player.tick = 1;
    visit_look_from(&visit, SETTINGS.visit_centre);
    check_looked(1, SETTINGS.visit_centre, "placed in the centre's chunk");
    visit_release(&visit);
}

static void a_visit_with_a_viewpoint_looks_at_once(void)
{
    Visit visit;
    opened(&visit, false);
    check_looked(1, SETTINGS.visit_centre, "as the session opens");
    visit_look_from(&visit, VIEWPOINT_CHUNK);
    check_looked(2, VIEWPOINT_CHUNK, "from its viewpoint");
    visit_release(&visit);
}

/* What lies far from the player is refused: a visit from a viewpoint would be left without it, and fails; one from
   the player's eyes asks again at its next look. */
static void a_far_refusal_fails_only_a_visit_from_a_viewpoint(void)
{
    for (int from_eyes = 0; from_eyes < 2; from_eyes++) {
        Visit visit;
        opened(&visit, from_eyes != 0);
        core.view.world.wants_far = 1;
        visit_step(&visit);
        check((visit.stage == VISIT_LISTEN) == (from_eyes != 0), "from its player's eyes %d: stage %d", from_eyes,
              (int)visit.stage);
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
    replaced_at_the_join();
    replaced_at_a_rejoin();
    replaced_after_the_session_opens();
    replaced_after_a_join_timed_out();
    closed_while_joining();
    play_loads_while_chunks_arrive();
    play_gives_up_on_a_silent_server();
    a_rejoin_counts_its_own_chunks();
    a_scripted_wait_is_bounded();
    a_visit_that_sees_from_its_player_looks_only_once_it_is_placed();
    a_rejoined_visit_looks_only_once_the_player_is_placed_again();
    a_player_placed_in_the_configured_centre_still_looks();
    a_visit_with_a_viewpoint_looks_at_once();
    a_far_refusal_fails_only_a_visit_from_a_viewpoint();
}
