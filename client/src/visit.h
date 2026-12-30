#ifndef MORK_CLIENT_VISIT_H
#define MORK_CLIENT_VISIT_H

#include <stdint.h>

#include "mork_core.h"
#include "visit_log.h"

/* A visit is the whole of what this client does with a server so far: connect, hold a session's
   chunks while listening to some ticks, leave in an orderly way, unless the client that drives it
   says it `stays`. Both mains drive it; call visit_step after every pump. The chunks it holds are
   those around where it looks from, which is the content's centre until it is told otherwise; one that
   sees from its player's eyes holds none until it is told, once the player is placed. */

/* Room for a path in the player's folder, wherever --player puts it. */
constexpr int VISIT_PATH_BYTES = 1024;

/* Has the client hold the content `identity` in place of what it holds, and prepare what depends on
   content alone, for a join's content stage: true once it does. False when it cannot, with the
   load's reason to decline the join in `decline` (MorkDecline_None for none) and its words, for the
   client's log, in `why`. `context` is the one visit_init was given. */
typedef bool (*VisitHold)(void *context, MorkContentIdentity identity, MorkDecline *decline, char *why,
                          size_t why_bytes);

/* Makes what the client holds of its own for the planned session of `spec`, before it opens, in place of what it
   held for the last: true once it does, with the GPU memory it takes in `bytes`. False, after saying why, when it
   cannot. */
typedef bool (*VisitStore)(void *context, const MorkSessionSpec *spec, uint64_t *bytes);

/* States into `limits` what the client holds of its own for the actors of the next session, their bytes a slot and
   for the kinds of the content held, and into `held` the bytes it holds of actors now, which that session keeps or
   lets go before it holds its own. False, after saying why, when it cannot. */
typedef bool (*VisitActorBytes)(void *context, MorkSessionLimits *limits, uint64_t *held);

/* Holds what the client draws the actors of the planned session with, whose table has `slots`, before it opens:
   true once it does. False, after saying why, when it cannot. */
typedef bool (*VisitActors)(void *context, uint32_t slots);

/* What a client that draws asks of a session. */
typedef struct {
    /* Its plan's limits, apart from the memory the budget leaves a session and the actors' bytes, which the visit
       reads at the join. */
    MorkSessionLimits limits;
    VisitStore store;
    /* Both nullptr, or both not. */
    VisitActorBytes actor_bytes;
    VisitActors actors;
    void *context;
} VisitDrawing;

typedef enum {
    VISIT_CONNECT,
    VISIT_JOIN,
    /* The server's key is new to the player, who is asked whether to trust it. */
    VISIT_TRUST,
    VISIT_LISTEN,
    VISIT_LEAVE,
    VISIT_DONE,
    /* After a join that ended at a changed key, the core forgets the key the player trusted at the
       address; the visit is done again once it has, or could not. */
    VISIT_FORGET,
} VisitStage;

/* What ended a visit, where the core tells it apart from the connection failing: the player is told
   each in content's words of its own. */
typedef enum {
    VISIT_CAUSE_NONE,
    /* The player joined the server again from another client. */
    VISIT_CAUSE_REPLACED,
    /* The content the client holds is not the announced world's. */
    VISIT_CAUSE_OTHER_CONTENT,
} VisitCause;

typedef struct Visit {
    MorkCore *core;
    const char *address;
    uint64_t ticks_wanted;
    /* What a retry starts again from. */
    const MorkSettings *settings;
    /* All zero but `limits.gpu_mesh_pages` of a client that draws nothing. */
    VisitDrawing drawing;
    /* The session planned at the content stage, once `planned`. */
    MorkSessionPlan plan;
    bool planned;
    /* When the planned session opened. */
    uint64_t opened_ms;
    /* Whether no view distance offered fits, which the client declines the join for: said again while the core's
       queue is full. */
    bool view_unfit;
    /* Whether a join that failed for this computer's memory still holds its seat, as the core's full queue
       refused the disconnect, which is asked again. */
    bool leaving_seat;
    /* What the player is told when the join is declined, indexed by the view's decline code. */
    const MorkText *decline_texts;
    /* Whether a server new to the player waits for the player's answer (visit_trust), or is
       trusted on first use without a question, as a client nobody watches must. */
    bool asks_trust;
    /* How the client holds the content a server announces when it holds other content. */
    VisitHold hold;
    void *hold_context;
    /* Whether the visit is leaving and joining the server again (visit_rejoin), until its new session opens. */
    bool rejoining;
    /* Whether the visit has rejoined, whose marks then name the last rejoin and are timed from `rejoin_ns`,
       when it began, or when a retry of it did; the marks of the first join are a run's only ones. */
    bool rejoined;
    uint64_t rejoin_ns;
    /* Whether the rejoin under way has given its old session's block back. */
    bool block_given_back;
    /* The chunk the visit looks from. */
    int32_t centre[3];
    /* Set by the client that drives the visit, before its session opens, when it sees from its player's eyes: it
       then looks from nowhere until the server has told where the player stands. */
    bool from_eyes;
    /* Whether the open session has been told where the visit looks from. */
    bool looked;
    uint64_t deadline_ms;
    /* Set by a client opened to play, from before it joins: once joined, the limit is on the time without a chunk
       taken in, not on the whole wait for the view. `chunks_taken_in` is the session's count of those
       (MorkWorldStats) at the last step. */
    bool for_play;
    uint64_t chunks_taken_in;
    /* When the client asked to connect, for the marks of its first chunk, of when it has meshed the
       near part of the view distance, and of when it could play, which is once it holds every chunk
       within the whole view distance. */
    uint64_t connect_ns;
    /* When the player was asked whether to trust the server: the time they take to answer is
       theirs, not the join's, so the marks leave it out. */
    uint64_t asked_ns;
    bool first_chunk;
    bool near_meshed;
    bool playable;
    /* Whether the visit waits for its view to settle (settle.h) before counting ticks_wanted,
       whether it has settled, and ticks_received when it did. */
    bool settle;
    bool settled;
    uint64_t ticks_at_settled;
    /* Whether the visit has heard the ticks it listens to and can play: the waits on the server are over. */
    bool heard;
    /* Set by the client that drives the visit, for as long as it still needs the session: a player plays in
       it, or the camera still draws from it. A visit that has heard its ticks keeps the session, and the
       time limit, which is for the waits, no longer runs. */
    bool stays;
    /* The session's block, while the client has given it to the core or not yet freed it. */
    void *session_block;
    uint64_t session_bytes;
    VisitStage stage;
    bool ok;
    /* Whether the server let the client in; until it does, a visit that ended may be retried. */
    bool joined;
    /* Why the join was turned away, by the server or by the client for the server's content;
       MorkDecline_None when it was not. */
    MorkDecline decline;
    /* Whether it was the client that declined, as the server's content could not be held here. */
    bool client_declined;
    /* Whether the content stage was met and its content held or found unholdable, and the decline
       its load gave then: the answer is said again while the core's queue is full, never loaded
       again. */
    bool content_staged;
    bool content_unheld;
    MorkDecline content_decline;
    /* Whether the server announces more actor slots than this client draws, which it declines instead of holding
       the server's content: said again while the core's queue is full. */
    bool actors_past_most;
    /* The server's key while the player is asked about it, or why it was not trusted; its verdict
       is MorkTrustVerdict_None otherwise. */
    MorkTrust trust;
    /* Whether the player forgot the key they trusted at the address after it changed, so that the
       next join judges the server as on first use. */
    bool forgotten;
    /* Why the join failed without the server's word; MorkFailure_None when it did not. */
    MorkFailure failure;
    /* What ended the visit, where the core tells it apart from the connection failing and the
       player is told it in words of its own; VISIT_CAUSE_NONE otherwise. */
    VisitCause cause;
    /* The player's known servers file, which the player mends by hand when it is damaged; empty if
       its path is too long to hold. */
    char known_servers[VISIT_PATH_BYTES];
    /* What the visit says: the client shows its shown lines (visit_log_shown). */
    VisitLog log;
} Visit;

/* The visit takes what it plans its sessions from, the centre and the time limit from `settings`, and gives up
   and fails once that limit, and the time the ticks it listens to take, have passed since it
   began (under `settle`, since it joined, and then since it settled), or, once one `for_play` has joined, since
   a chunk was last taken in; the time the player takes to answer whether they trust the server is not counted.
   `drawing` is null for a client that draws nothing. */
void visit_init(Visit *visit, MorkCore *core, const char *address, uint64_t ticks_wanted,
                const MorkSettings *settings, bool asks_trust, bool settle, VisitHold hold, void *hold_context,
                const VisitDrawing *drawing);
void visit_step(Visit *visit);
/* The player's answer to whether they trust the server's key: the join goes on, or ends refused.
   Nothing unless the visit is at VISIT_TRUST. */
void visit_trust(Visit *visit, bool trusted);
/* Whether the visit ended at a key other than the one the player trusted at the address, and the
   player may forget that one. */
bool visit_can_forget(const Visit *visit);
/* Starts forgetting the key the player trusted at the address, which they do on their operator's
   word that it changed: the next join asks them whether to trust the key the server offers, as on
   first use, unless their launcher vouches for that key. Only when visit_can_forget. The visit is at
   VISIT_FORGET until the core is done, or for as long as it would wait on a server, then done again:
   `forgotten`, or failed for the known servers file (MorkFailure_Pins), which is left as it was. */
void visit_forget(Visit *visit);
/* Says which chunk the client looks from now: the chunks the session holds follow it. Nothing
   while the visit holds no session, or sees from its player's eyes and the player is not yet placed.
   An error fails the visit. */
void visit_look_from(Visit *visit, const int32_t chunk[3]);
/* Leaves the server and joins it again, for a session sized for the player's view distance as it now is:
   the session ends and the connection closes, then the visit is done again from the connect, looking from
   where it did, and asks no question, as the server is trusted and its content held. Nothing unless the
   visit is at VISIT_LISTEN. A disconnect the core's full queue refuses is asked again. A rejoin that ends short of
   its new session ends the visit as a first join does, its session and seat given up, to be retried once the core
   has let the old block go. */
void visit_rejoin(Visit *visit);
bool visit_done(const Visit *visit);
/* A visit that ended before the server let the client in, or a rejoin that ended short of its session, and holds
   no block, can begin again, unless it ended replaced. */
bool visit_can_retry(const Visit *visit);
/* Begins the visit again, with its time limit afresh. Only when visit_can_retry. */
void visit_retry(Visit *visit);
/* Frees the session's block if the visit still has one. Call only once the core has shut down,
   as only then is the block the client's whatever the visit's stage. */
void visit_release(Visit *visit);

#endif
