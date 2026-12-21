#include "visit.h"

#include <inttypes.h>
#include <stdio.h>
#include <string.h>

#include "admission.h"
#include "platform.h"
#include "report.h"
#include "settle.h"

/* Sets what each attempt at the visit starts from; the log runs on across them. */
static void begin(Visit *visit)
{
    memcpy(visit->centre, visit->settings->visit_centre, sizeof visit->centre);
    visit->deadline_ms = now_ms() + visit->settings->visit_timeout_ms;
    visit->connect_ns = 0;
    visit->first_chunk = false;
    visit->near_meshed = false;
    visit->playable = false;
    visit->settled = false;
    visit->ticks_at_settled = 0;
    visit->heard = false;
    visit->stage = VISIT_CONNECT;
    visit->ok = true;
    visit->joined = false;
    visit->decline = MorkDecline_None;
    visit->client_declined = false;
    visit->content_staged = false;
    visit->content_unheld = false;
    visit->content_decline = MorkDecline_None;
    visit->actors_past_most = false;
    visit->trust = (MorkTrust){};
    visit->forgotten = false;
    visit->failure = MorkFailure_None;
    visit->cause = VISIT_CAUSE_NONE;
}

void visit_init(Visit *visit, MorkCore *core, const char *address, uint64_t ticks_wanted,
                const MorkSettings *settings, bool asks_trust, bool settle, VisitHold hold, void *hold_context)
{
    memset(visit, 0, sizeof *visit);
    visit->core = core;
    visit->address = address;
    visit->ticks_wanted = ticks_wanted;
    visit->settings = settings;
    visit->spec = settings->session;
    visit->decline_texts = settings->decline_texts;
    visit->asks_trust = asks_trust;
    visit->settle = settle;
    visit->hold = hold;
    visit->hold_context = hold_context;
    visit->log = visit_log_to_stdout();
    if (mork_core_known_servers(core, visit->known_servers, sizeof visit->known_servers) != MorkResult_Ok) {
        visit_log_show(&visit->log, "the player's known servers file has a path too long to show");
    }
    begin(visit);
}

bool visit_done(const Visit *visit)
{
    return visit->stage == VISIT_DONE;
}

bool visit_can_retry(const Visit *visit)
{
    return visit_done(visit) && !visit->ok && !visit->joined;
}

void visit_retry(Visit *visit)
{
    visit_log_show(&visit->log, "retrying the join");
    begin(visit);
}

void visit_release(Visit *visit)
{
    if (visit->session_block != nullptr) {
        block_free(visit->session_block);
        report_block_freed(visit->session_bytes);
        visit->session_block = nullptr;
    }
}

static void fail(Visit *visit, const char *reason)
{
    visit_log_show(&visit->log, "FAIL: %s", reason);
    visit->ok = false;
    visit->stage = VISIT_DONE;
}

static void finish(Visit *visit, const MorkView *view)
{
    visit_log_show(&visit->log,
                   "link: sent %" PRIu64 " datagrams %" PRIu64 " bytes, received %" PRIu64 " datagrams %" PRIu64
                   " bytes, dropped %" PRIu64,
                   view->link.datagrams_sent, view->link.bytes_sent, view->link.datagrams_received,
                   view->link.bytes_received, view->link.datagrams_dropped);
    visit_log_show(&visit->log, "visit-result OK");
    visit->stage = VISIT_DONE;
}

/* Says which build the server is and which content it runs, by its full digest, which is what a
   player or an operator needs to tell a server that declined or joined from one that was meant. */
static void log_server(Visit *visit, const MorkAnnouncement *announcement)
{
    visit_log_show(&visit->log, "server: build %s, content 0x%016" PRIx64, (const char *)announcement->build_id,
                   announcement->content.full);
}

/* Fails the visit with the reason the player is shown, text from content by the view's code, and
   keeps what differed in the log, unshown (visit_log_declined). */
static void declined(Visit *visit, const MorkView *view)
{
    /* A server that declined at the hello announced nothing; any announcement names its build. A
       join the client declined has said so at its content stage. */
    if (view->announcement.build_id[0] != '\0' && !visit->client_declined) {
        log_server(visit, &view->announcement);
    }
    visit->decline = view->decline;
    visit_log_declined(&visit->log, visit->decline_texts[view->decline].chars, &view->decline_detail);
    fail(visit, visit->client_declined ? "the client declined the server's content" : "the server declined the join");
}

/* The join's content stage: the server's content is held, as the client's own or as this server
   sent it, and the client asks for a seat; else the client has its content loaded in its place and
   asks then, or declines the join for the reason the load gives. A client that draws the server's actors
   declines a server announcing more slots than it draws, before it holds anything, so that no actor the
   server tells of is left undrawn. An answer the core's full queue refuses stays at the stage, said again
   at the next step; the content is loaded once. */
static void content_stage(Visit *visit, const MorkView *view)
{
    if (!visit->content_staged) {
        visit->content_staged = true;
        log_server(visit, &view->announcement);
        Admission admission = admission_for_stage(view->announcement.actors, visit->spec.remote_actors,
                                                  view->held_content_matches != 0);
        if (admission == ADMISSION_REFUSE_ACTORS) {
            visit_log_show(&visit->log, "the server announces %" PRIu32 " actor slots, more than the %" PRIu32
                                        " this client draws",
                           view->announcement.actors, visit->spec.remote_actors);
            visit->actors_past_most = true;
        } else if (admission == ADMISSION_HOLD_CONTENT) {
            char why[MORK_CACHE_WHY_BYTES] = "";
            MorkDecline decline = MorkDecline_None;
            if (visit->hold == nullptr
                || !visit->hold(visit->hold_context, view->announcement.content, &decline, why, sizeof why)) {
                visit_log_show(&visit->log, "the server's content cannot be held here: %s", why);
                visit->content_unheld = true;
                visit->content_decline = decline;
            } else {
                visit_log_show(&visit->log, "holding the server's content 0x%016" PRIx64,
                               view->announcement.content.full);
            }
        }
    }
    if (visit->actors_past_most) {
        MorkResult said = mork_core_decline_join_for_actors(visit->core, visit->spec.remote_actors);
        if (said == MorkResult_QueueFull) {
            return;
        }
        if (said != MorkResult_Ok) {
            fail(visit, "the core gave an error for the decline");
        } else {
            visit->client_declined = true;
        }
        return;
    }
    if (visit->content_unheld) {
        MorkResult said = mork_core_decline_join(visit->core, (uint32_t)visit->content_decline);
        if (said == MorkResult_QueueFull) {
            return;
        }
        if (said != MorkResult_Ok) {
            fail(visit, "the core gave an error for the decline");
        } else if (visit->content_decline == MorkDecline_None) {
            /* Given up without a reason the server is told. */
            fail(visit, "the server's content could not be held");
        } else {
            visit->client_declined = true;
        }
        return;
    }
    MorkResult asked = mork_core_join(visit->core);
    if (asked != MorkResult_Ok && asked != MorkResult_QueueFull) {
        fail(visit, "the core gave an error for the join");
    }
}

void visit_trust(Visit *visit, bool trusted)
{
    if (visit->stage != VISIT_TRUST) {
        return;
    }
    if (mork_core_trust(visit->core, trusted ? 1 : 0) != MorkResult_Ok) {
        fail(visit, "the core gave an error for the answer about the server's key");
        return;
    }
    visit_log_show(&visit->log, trusted ? "trusting the server's key" : "not trusting the server's key");
    visit->connect_ns += now_ns() - visit->asked_ns;
    /* The time limit is for the waits on the server, which begin again. */
    visit->deadline_ms = now_ms() + visit->settings->visit_timeout_ms;
    visit->stage = VISIT_JOIN;
}

/* The server's key is new to the player: they are asked, or, when nobody is there to ask, it is
   trusted on first use. */
static void asked(Visit *visit, const MorkView *view)
{
    visit_log_show(&visit->log, "the server's key is new to this player: %s", view->trust.offered);
    visit->trust = view->trust;
    visit->asked_ns = now_ns();
    visit->stage = VISIT_TRUST;
    if (!visit->asks_trust) {
        visit_trust(visit, true);
    }
}

/* Fails the visit for a key the player does not trust: one they would not, or one other than the
   key they trusted at that address, which is never asked about. */
static void untrusted(Visit *visit, const MorkView *view)
{
    visit->trust = view->trust;
    if (view->trust.verdict == MorkTrustVerdict_Changed) {
        visit_log_show(&visit->log, "the server's key changed: it offers %s, the player trusted %s",
                       view->trust.offered, view->trust.pinned);
        visit_log_show(&visit->log, "the key the player trusted is kept in %s", visit->known_servers);
        fail(visit, "the server's key changed");
    } else {
        visit_log_show(&visit->log, "the player did not trust the key %s", view->trust.offered);
        fail(visit, "the server is not trusted");
    }
}

bool visit_can_forget(const Visit *visit)
{
    return visit_can_retry(visit) && visit->trust.verdict == MorkTrustVerdict_Changed && !visit->forgotten;
}

void visit_forget(Visit *visit)
{
    if (!visit_can_forget(visit)) {
        return;
    }
    if (mork_core_forget_server(visit->core, visit->address) != MorkResult_Ok) {
        fail(visit, "the core gave an error when asked to forget the key trusted at the address");
        return;
    }
    visit_log_show(&visit->log, "forgetting the key trusted at %s", visit->address);
    /* The file is the player's, and another program may hold it: forgetting is waited for no
       longer than a server is. */
    visit->deadline_ms = now_ms() + visit->settings->visit_timeout_ms;
    visit->stage = VISIT_FORGET;
}

/* Fails the visit for a key not forgotten, as the known servers file could not be read or
   written, or not `in_time`: the player is to mend it. */
static void unforgotten(Visit *visit, const char *in_time)
{
    visit->failure = MorkFailure_Pins;
    visit_log_show(&visit->log, "could not forget the key trusted at %s: %s could not be read or written%s",
                   visit->address, visit->known_servers, in_time);
    fail(visit, "the key trusted at the address is not forgotten");
}

/* The core forgot the key, or could not: the visit is done again either way. */
static void forget_step(Visit *visit, const MorkView *view)
{
    if (view->state == MorkConnState_Forgotten) {
        visit->forgotten = true;
        visit_log_show(&visit->log, "forgot the key trusted at %s: the next join asks afresh, unless --trust-key vouches",
                       visit->address);
        visit->stage = VISIT_DONE;
    } else if (view->state == MorkConnState_Failed) {
        unforgotten(visit, "");
    }
}

/* Tells the core where the visit looks from: it wants the chunks around there, nearest first, and
   lets go those left behind. False, after failing the visit, when the core gives an error. */
static bool look(Visit *visit)
{
    const int32_t *centre = visit->centre;
    if (mork_core_look_from(visit->core, centre[0], centre[1], centre[2], visit->settings->visit_view_distance)
        != MorkResult_Ok) {
        fail(visit, "the core gave an error for the view distance");
        return false;
    }
    return true;
}

void visit_look_from(Visit *visit, const int32_t chunk[3])
{
    if (visit->stage == VISIT_LISTEN && memcmp(visit->centre, chunk, sizeof visit->centre) != 0) {
        memcpy(visit->centre, chunk, sizeof visit->centre);
        look(visit);
    }
}

/* Says what the frozen session block holds for the drawn actors: nothing is said of a session that draws none. */
static void report_actors_table(const Visit *visit, const MorkAnnouncement *announcement)
{
    MorkActorsView actors = {};
    if (mork_core_actors_view(visit->core, &actors) != MorkResult_Ok) {
        return;
    }
    MorkSessionSpec bare = visit->spec;
    bare.actors = 0;
    bare.remote_actors = 0;
    MorkFootprint without = {};
    if (mork_core_session_footprint(visit->core, &bare, announcement, &without) == MorkResult_Ok) {
        report_actors_frozen(actors.capacity, visit->session_bytes - without.bytes);
    }
}

/* Gives the core a block for the session, and looks from the visit's centre. False, after
   failing the visit, on any error; a block given stays the visit's to free. */
static bool open_session(Visit *visit, const MorkView *view)
{
    /* The world is the one the server announced, which the client has already judged its own. */
    const MorkAnnouncement *announcement = &view->announcement;
    MorkFootprint footprint = {};
    MorkResult sized = mork_core_session_footprint(visit->core, &visit->spec, announcement, &footprint);
    if (sized == MorkResult_OtherContent) {
        visit->cause = VISIT_CAUSE_OTHER_CONTENT;
        fail(visit, "the content held is not the content the server announced");
        return false;
    }
    if (sized != MorkResult_Ok) {
        fail(visit, "the core gave an error for the session's spec");
        return false;
    }
    visit->session_block = block_alloc(footprint.bytes, footprint.alignment);
    if (visit->session_block == nullptr) {
        fail(visit, "no memory for the session's block");
        return false;
    }
    if (mork_core_session_begin(visit->core, visit->session_block, footprint.bytes, &visit->spec) != MorkResult_Ok) {
        block_free(visit->session_block);
        visit->session_block = nullptr;
        fail(visit, "the core gave an error for the session");
        return false;
    }
    visit->session_bytes = footprint.bytes;
    report_block_frozen("session", visit->session_bytes);
    report_actors_table(visit, announcement);
    MorkViewDistance seen = visit->settings->visit_view_distance;
    MorkViewDistanceMetres metres = visit->settings->visit_view_distance_m;
    const MorkViewSettings *fog = &visit->settings->view;
    visit_log_show(&visit->log,
                   "holding a session of %" PRIu64 " bytes, seeing %" PRIu32 " chunks each way and %" PRIu32
                   " up and down: %" PRIu32 " m each way and %" PRIu32 " m up and down, coarser from %" PRIu32
                   " m and %" PRIu32 " m, fog from %g m to %g m",
                   visit->session_bytes, seen.horizontal, seen.vertical, metres.horizontal, metres.vertical,
                   metres.coarse_beyond[0], metres.coarse_beyond[1], (double)fog->fog_start_m,
                   (double)fog->fog_end_m);
    return look(visit);
}

static void listen_step(Visit *visit, const MorkView *view)
{
    if (view->state == MorkConnState_Failed) {
        fail(visit, "the connection failed");
        return;
    }
    if (view->state == MorkConnState_Closed) {
        fail(visit, "the server ended the session early");
        return;
    }
    if (view->state == MorkConnState_Replaced) {
        visit->cause = VISIT_CAUSE_REPLACED;
        fail(visit, "the player joined this server again from another client, which plays on");
        return;
    }
    if (view->world.wants_refused > 0) {
        fail(visit, "the server refused a chunk");
        return;
    }
    if (!visit->first_chunk && view->world.chunks_resident > 0) {
        visit->first_chunk = true;
        report_mark("connect-to-first-chunk", visit->connect_ns);
    }
    const MorkWorldStats *world = &view->world;
    if (!visit->near_meshed && world->near_chunks > 0 && world->near_meshed >= world->near_chunks) {
        visit->near_meshed = true;
        report_mark("connect-to-near-meshed", visit->connect_ns);
    }
    /* Every chunk within the view distance held ends the join (D-CBCY4M2MH23FPM7A; owner, 2026-12-12). */
    if (!visit->playable && world->view_distance_chunks > 0
        && world->view_distance_resident >= world->view_distance_chunks) {
        visit->playable = true;
        report_mark("connect-to-playable", visit->connect_ns);
    }
    if (visit->settle && !visit->settled && settle_view_settled(view, visit->near_meshed, visit->playable)) {
        visit->settled = true;
        visit->ticks_at_settled = view->ticks_received;
        report_mark("connect-to-settled", visit->connect_ns);
        visit_log_show(&visit->log, "settled: at server tick %" PRIu64 ", %" PRIu64 " ticks heard",
                       view->last_server_tick, view->ticks_received);
        visit->deadline_ms = now_ms() + visit->settings->visit_timeout_ms;
        if (view->server_tick_hz > 0) {
            visit->deadline_ms += ticks_to_ns(visit->ticks_wanted, view->server_tick_hz) / NANOS_PER_MILLI;
        }
    }
    if (visit->settle) {
        if (!visit->settled || view->ticks_received < visit->ticks_at_settled
            || view->ticks_received - visit->ticks_at_settled < visit->ticks_wanted) {
            return;
        }
    } else if (view->ticks_received < visit->ticks_wanted || !visit->playable) {
        return;
    }
    visit->heard = true;
    if (visit->stays) {
        return;
    }
    visit_log_show(&visit->log, "heard %" PRIu64 " ticks, up to server tick %" PRIu64 ", holding %" PRIu32 " chunks",
                   view->ticks_received, view->last_server_tick, view->world.chunks_resident);
    if (mork_core_session_end(visit->core) != MorkResult_Ok || mork_core_disconnect(visit->core) != MorkResult_Ok) {
        fail(visit, "could not leave");
        return;
    }
    /* The time limit is for the waits on the server, which begin again with the goodbye. */
    visit->deadline_ms = now_ms() + visit->settings->visit_timeout_ms;
    visit->stage = VISIT_LEAVE;
}

void visit_step(Visit *visit)
{
    const MorkView *view = mork_core_view(visit->core);
    if (view == nullptr) {
        if (visit->stage != VISIT_DONE) {
            fail(visit, "the core gave an error for the view");
        }
        return;
    }
    /* The time limit is for the waits on the server and on the player's files: the player answers
       in their own time, and a visit that has heard its ticks waits on nothing while it stays. */
    bool waiting = visit->stage != VISIT_DONE && visit->stage != VISIT_TRUST
                && !(visit->stage == VISIT_LISTEN && visit->heard);
    if (waiting && now_ms() > visit->deadline_ms) {
        if (visit->stage == VISIT_FORGET) {
            unforgotten(visit, " in time");
        } else {
            fail(visit, "timed out");
        }
        return;
    }
    switch (visit->stage) {
    case VISIT_CONNECT:
        /* A retry after a join that timed out finds the core still at that join, which a server
           may never answer: it gives it up, and connects once the core has let it go. One after a
           forget that timed out waits until the core is done with the file. */
        if (view->state == MorkConnState_Connecting || view->state == MorkConnState_Trusting
            || view->state == MorkConnState_AwaitingContent || view->state == MorkConnState_Connected) {
            if (mork_core_disconnect(visit->core) != MorkResult_Ok) {
                fail(visit, "could not end the join that timed out");
            }
            return;
        }
        if (view->state == MorkConnState_Closing || view->state == MorkConnState_Forgetting) {
            return;
        }
        visit->connect_ns = now_ns();
        if (mork_core_connect(visit->core, visit->address) != MorkResult_Ok) {
            fail(visit, "the core gave an error for the connect");
            return;
        }
        visit_log_show(&visit->log, "connecting to %s", visit->address);
        visit->stage = VISIT_JOIN;
        break;
    case VISIT_JOIN:
        if (view->state == MorkConnState_Connected) {
            visit->joined = true;
            /* The join's time, its content stage and any fetch in it, less a question of trust's wait. */
            report_mark("connect-to-joined", visit->connect_ns);
            visit_log_show(&visit->log, "joined: server ticks %" PRIu32 " times a second", view->server_tick_hz);
            /* The time limit is for the waits; under --settle the wait to settle is bounded by
               visit.timeout_ms and the ticks' time is added at the settle. */
            if (visit->settle) {
                visit->deadline_ms = now_ms() + visit->settings->visit_timeout_ms;
            } else if (view->server_tick_hz > 0) {
                visit->deadline_ms += ticks_to_ns(visit->ticks_wanted, view->server_tick_hz) / NANOS_PER_MILLI;
            }
            if (open_session(visit, view)) {
                visit->stage = VISIT_LISTEN;
            }
        } else if (view->state == MorkConnState_AwaitingContent) {
            content_stage(visit, view);
        } else if (view->state == MorkConnState_Trusting) {
            asked(visit, view);
        } else if (view->state == MorkConnState_Untrusted) {
            untrusted(visit, view);
        } else if (view->state == MorkConnState_Declined) {
            declined(visit, view);
        } else if (view->state == MorkConnState_Failed) {
            visit->failure = view->failure;
            if (view->failure == MorkFailure_Pins) {
                visit_log_show(&visit->log, "the servers this player trusts could not be read or written: %s",
                               visit->known_servers);
            } else if (view->failure == MorkFailure_Cache) {
                visit_log_show(&visit->log, "the content cache could not hold the server's content: %s",
                               (const char *)view->decline_detail.text);
            }
            fail(visit, "could not join");
        }
        break;
    case VISIT_TRUST:
        /* The player's answer moves the visit on. */
        break;
    case VISIT_LISTEN:
        listen_step(visit, view);
        break;
    case VISIT_LEAVE:
        if (view->state == MorkConnState_Closed && view->session == MorkSessionState_Absent) {
            visit_release(visit);
            finish(visit, view);
        } else if (view->state == MorkConnState_Failed) {
            fail(visit, "the connection failed while leaving");
        } else if (view->state == MorkConnState_Replaced) {
            visit->cause = VISIT_CAUSE_REPLACED;
            fail(visit, "the player joined this server again from another client while this one left");
        }
        break;
    case VISIT_FORGET:
        forget_step(visit, view);
        break;
    case VISIT_DONE:
        break;
    }
}
